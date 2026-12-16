//! 返す値を札つきのバイト列に詰め、JS の側の1回の呼び出し（`packed.js` の `unpack`）で JS の値に組む。
//!
//! serde-wasm-bindgen は、オブジェクト1つ・欄1つごとに Rust から JS を呼ぶ。ここでは値の全部を1つのバイト列に
//! 書き、境界を越えるのを1回にする。組む値は、tsify の `Ts::from_rust`（serde-wasm-bindgen）が作る値と同じにする:
//! 欄の順、`null` と `undefined`、欠けた欄、`-0`、マップの形（素のオブジェクトか `Map` か）、JS の数にできない
//! 整数のエラー。設定は返す型の `Tsify::SERIALIZATION_CONFIG` から取る。
//!
//! 構造体の欄の名前の並び（形）と列挙の名前には番号を振り、初めて送るときだけ文字列を送る。JS の側は送られた
//! 定義を覚え、以後は番号で引く。

use serde::ser::{self, Serialize};
use std::cell::RefCell;
use std::collections::HashMap;
use std::fmt::{self, Write as _};
use std::hash::{BuildHasherDefault, Hasher};
use tsify::{Ts, Tsify};
use wasm_bindgen::prelude::{wasm_bindgen, JsError, JsValue};

#[wasm_bindgen(module = "/src/packed.js")]
extern "C" {
    /// `shapes` の形の定義を覚えてから、`bytes` を JS の値に組む。
    #[wasm_bindgen(js_name = unpack, catch)]
    fn unpack_in_js(shapes: &[u8], bytes: &[u8]) -> Result<JsValue, JsValue>;

    /// [`unpack_in_js`] で組んだ配列の要素を、`target` の配列の後ろへ足す。`target` が `undefined` なら、組んだ配列を返す。
    #[wasm_bindgen(js_name = unpackAppend, catch)]
    fn unpack_append_in_js(
        shapes: &[u8],
        bytes: &[u8],
        target: &JsValue,
    ) -> Result<JsValue, JsValue>;
}

// 札。`packed.js` の `value` と揃える。
const NULL: u8 = 0;
const UNDEFINED: u8 = 1;
const FALSE: u8 = 2;
const TRUE: u8 = 3;
const F64: u8 = 4;
const U8: u8 = 5;
const I32: u8 = 6;
const STR: u8 = 7;
const NAME_REF: u8 = 8;
const NAME_DEF: u8 = 9;
const ARRAY: u8 = 10;
const OBJECT: u8 = 11;
const STRUCT: u8 = 12;
const MAP: u8 = 13;
const BIGINT: u8 = 14;
const BYTES: u8 = 15;

/// 並びを1回で詰める要素の数。全部を1度に詰めると、詰めたバイト列が要素の数に比例して大きくなる
/// （10 万手の棋譜の `nodes` で、線形メモリの山が 28 MB から 86 MB になった）。
const CHUNK: usize = 256;

/// 使い終えた詰め先を持ち回る大きさの上限（バイト）。大きな値を1度返した後に、その大きさを持ち続けない。
const KEPT_CAPACITY: usize = 1 << 20;

/// `&'static str` の番地と長さ。serde は欄と列挙の名前を `&'static str` で渡すので、文字を比べずに見分けられる。
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct StaticText(usize, usize);

impl StaticText {
    fn of(text: &'static str) -> Self {
        Self(text.as_ptr() as usize, text.len())
    }

    /// 直近の名前を置く場所。
    fn slot(self) -> usize {
        ((self.0 >> 3) ^ (self.0 >> 12)) & (SLOTS - 1)
    }
}

/// 直近に引いた名前と形を置く場所の数。値は1か所に1つ置き、同じ場所に来た別の値で上書きする。
/// 置いた値は、使う前に鍵の全部を比べるので、場所が重なっても違う番号を返さない。
const SLOTS: usize = 512;

/// 欄の名前の並びの番地から、直近の形を置く場所を決めるハッシュ（FNV-1a の混ぜ方）。
const SHAPE_HASH_START: u64 = 0xcbf2_9ce4_8422_2325;

fn mix_shape_hash(hash: u64, key: StaticText) -> u64 {
    (hash ^ key.0 as u64).wrapping_mul(0x0000_0100_0000_01b3)
}

/// 番地を混ぜるだけの速いハッシュ（FxHash と同じ混ぜ方）。鍵は外から来ないので、衝突を狙われない。
#[derive(Default)]
struct AddressHasher(u64);

impl Hasher for AddressHasher {
    fn write(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.write_u64(u64::from(*byte));
        }
    }

    fn write_u64(&mut self, value: u64) {
        self.0 = (self.0.rotate_left(5) ^ value).wrapping_mul(0x51_7c_c1_b7_27_22_0a_95);
    }

    fn write_usize(&mut self, value: usize) {
        self.write_u64(value as u64);
    }

    fn finish(&self) -> u64 {
        self.0
    }
}

type AddressMap<K, V> = HashMap<K, V, BuildHasherDefault<AddressHasher>>;

/// JS の側へ送った定義と、持ち回る作業の場所。
///
/// 送った定義は JS の側も同じ番号で覚えている。詰めるのが途中で失敗すると、その回に振った番号の定義は JS に
/// 届かないので、全部を忘れて番号を 0 から振り直す（JS の側の古い定義は、同じ番号の新しい定義で上書きされる）。
struct Sent {
    /// 列挙の名前の番号。
    names: AddressMap<StaticText, u16>,
    /// 直近に引いた名前と番号。
    name_slots: Vec<(StaticText, u16)>,
    /// 形（構造体の欄の名前の並び）の番号。
    shapes: AddressMap<Box<[StaticText]>, u16>,
    /// 番号ごとの形の欄の名前。
    shape_keys: Vec<Box<[StaticText]>>,
    /// 直近に引いた形の番号。
    shape_slots: Vec<Option<u16>>,
    /// まだ JS へ送っていない形の定義。
    shape_defs: Vec<u8>,
    out: Vec<u8>,
    key_names: Vec<&'static str>,
}

impl Default for Sent {
    fn default() -> Self {
        Self {
            names: AddressMap::default(),
            // 番地 0 の名前は無いので、空きの印になる。
            name_slots: vec![(StaticText(0, 0), 0); SLOTS],
            shapes: AddressMap::default(),
            shape_keys: Vec::new(),
            shape_slots: vec![None; SLOTS],
            shape_defs: Vec::new(),
            out: Vec::new(),
            key_names: Vec::new(),
        }
    }
}

impl Sent {
    /// 送った定義を全部忘れる。持ち回る作業の場所は残す。
    fn forget(&mut self) {
        self.names.clear();
        self.name_slots.fill((StaticText(0, 0), 0));
        self.shapes.clear();
        self.shape_keys.clear();
        self.shape_slots.fill(None);
        self.shape_defs.clear();
    }

    /// 列挙の名前 `name` の番号と、初めての名前か。
    fn name(&mut self, name: &'static str) -> Result<(u16, bool), PackError> {
        let key = StaticText::of(name);
        let slot = key.slot();
        if let Some(&(cached, id)) = self.name_slots.get(slot) {
            if cached == key {
                return Ok((id, false));
            }
        }
        let (id, new) = match self.names.get(&key) {
            Some(&id) => (id, false),
            None => {
                let id = u16::try_from(self.names.len())
                    .map_err(|_| PackError("too many names to pack".into()))?;
                self.names.insert(key, id);
                (id, true)
            }
        };
        if let Some(cached) = self.name_slots.get_mut(slot) {
            *cached = (key, id);
        }
        Ok((id, new))
    }

    /// 欄の名前の並び `names`（`hash` は名前の番地から作ったハッシュ）の形の番号。初めての形は、定義を送る分に足す。
    fn shape(&mut self, hash: u64, names: &[&'static str]) -> Result<u16, PackError> {
        let slot = (hash ^ (hash >> 29)) as usize & (SLOTS - 1);
        if let Some(Some(id)) = self.shape_slots.get(slot).copied() {
            let same = |known: &[StaticText]| {
                known.len() == names.len()
                    && known
                        .iter()
                        .zip(names)
                        .all(|(key, name)| *key == StaticText::of(name))
            };
            if self
                .shape_keys
                .get(usize::from(id))
                .is_some_and(|known| same(known))
            {
                return Ok(id);
            }
        }
        let keys: Box<[StaticText]> = names.iter().map(|name| StaticText::of(name)).collect();
        let id = match self.shapes.get(&keys).copied() {
            Some(id) => id,
            None => self.define_shape(keys, names)?,
        };
        if let Some(cached) = self.shape_slots.get_mut(slot) {
            *cached = Some(id);
        }
        Ok(id)
    }

    fn define_shape(
        &mut self,
        keys: Box<[StaticText]>,
        names: &[&'static str],
    ) -> Result<u16, PackError> {
        let id = u16::try_from(self.shapes.len())
            .map_err(|_| PackError("too many shapes to pack".into()))?;
        let count =
            u16::try_from(names.len()).map_err(|_| PackError("too many fields to pack".into()))?;
        self.shape_defs.extend_from_slice(&id.to_le_bytes());
        self.shape_defs.extend_from_slice(&count.to_le_bytes());
        for name in names {
            let len =
                u32::try_from(name.len()).map_err(|_| PackError("too long to pack".into()))?;
            self.shape_defs.extend_from_slice(&len.to_le_bytes());
            self.shape_defs.extend_from_slice(name.as_bytes());
        }
        self.shapes.insert(keys.clone(), id);
        self.shape_keys.push(keys);
        Ok(id)
    }
}

thread_local! {
    static SENT: RefCell<Sent> = RefCell::new(Sent::default());
}

/// 詰めるときの失敗。文言は serde-wasm-bindgen の失敗と同じにする。
#[derive(Debug)]
struct PackError(String);

impl fmt::Display for PackError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for PackError {}

impl ser::Error for PackError {
    fn custom<T: fmt::Display>(message: T) -> Self {
        Self(message.to_string())
    }
}

/// `T` の値を JS の値にする失敗を、tsify の `Ts::from_rust` の失敗と同じ文言の `Error` にする。
fn serialize_error<T>(error: &PackError) -> JsError {
    // serde-wasm-bindgen の失敗は JS の `Error` を `String()` で書くので、`Error: ` が付く。
    JsError::new(&format!(
        "Failed to serialize type `{}` into JsValue: Error: {}",
        std::any::type_name::<T>(),
        error.0
    ))
}

/// `packed.js` が投げた値を `Error` にする。投げるのは、詰めたバイト列と JS の側の読み方が食い違ったときだけ。
fn unpack_error(thrown: &JsValue) -> JsError {
    let detail = thrown.as_string().unwrap_or_else(|| format!("{thrown:?}"));
    JsError::new(&format!("返す値を JS の値に組めない: {detail}"))
}

struct Packer<'a> {
    sent: &'a mut Sent,
    out: Vec<u8>,
    /// 組んでいる途中の構造体の欄の名前。入れ子の構造体は後ろに積む。
    key_names: Vec<&'static str>,
    missing_as_null: bool,
    maps_as_objects: bool,
    large_numbers_as_bigints: bool,
}

impl<'a> Packer<'a> {
    fn new<T: Tsify>(sent: &'a mut Sent) -> Self {
        let config = T::SERIALIZATION_CONFIG;
        let mut out = std::mem::take(&mut sent.out);
        out.clear();
        let key_names = std::mem::take(&mut sent.key_names);
        Self {
            sent,
            out,
            key_names,
            missing_as_null: config.missing_as_null,
            maps_as_objects: config.hashmap_as_object,
            large_numbers_as_bigints: config.large_number_types_as_bigints,
        }
    }

    /// 持ち回る場所を返す。失敗した回なら、送った定義を全部忘れる。
    fn finish(mut self, failed: bool) {
        if failed {
            self.sent.forget();
        }
        self.out.clear();
        if self.out.capacity() > KEPT_CAPACITY {
            self.out = Vec::new();
        }
        self.key_names.clear();
        self.sent.out = self.out;
        self.sent.key_names = self.key_names;
    }

    fn put_u16(&mut self, value: u16) {
        self.out.extend_from_slice(&value.to_le_bytes());
    }

    fn put_len(&mut self, len: usize) -> Result<(), PackError> {
        let len = u32::try_from(len).map_err(|_| PackError("too long to pack".into()))?;
        self.out.extend_from_slice(&len.to_le_bytes());
        Ok(())
    }

    fn put_text(&mut self, tag: u8, text: &str) -> Result<(), PackError> {
        self.out.push(tag);
        self.put_len(text.len())?;
        self.out.extend_from_slice(text.as_bytes());
        Ok(())
    }

    /// 札と、後で数を書き込む 4 バイトを置き、数を書く位置を返す。
    fn begin_counted(&mut self, tag: u8) -> usize {
        self.out.push(tag);
        let at = self.out.len();
        self.out.extend_from_slice(&[0; 4]);
        at
    }

    fn write_count(&mut self, at: usize, count: u32) {
        if let Some(slot) = self.out.get_mut(at..at + 4) {
            slot.copy_from_slice(&count.to_le_bytes());
        }
    }

    /// 列挙の名前。初めての名前は文字列を、2回目からは番号を書く。
    fn name(&mut self, name: &'static str) -> Result<(), PackError> {
        let (id, new) = self.sent.name(name)?;
        if new {
            self.out.push(NAME_DEF);
            self.put_u16(id);
            self.put_len(name.len())?;
            self.out.extend_from_slice(name.as_bytes());
        } else {
            self.out.push(NAME_REF);
            self.put_u16(id);
        }
        Ok(())
    }

    /// 書いたバイト列を JS の値に組む。送っていない形の定義を一緒に渡す。
    fn unpack(&mut self, target: Option<&JsValue>) -> Result<JsValue, JsValue> {
        let result = match target {
            None => unpack_in_js(&self.sent.shape_defs, &self.out),
            Some(target) => unpack_append_in_js(&self.sent.shape_defs, &self.out, target),
        };
        self.sent.shape_defs.clear();
        result
    }
}

/// 数を書く位置と、書いた数。
struct Counted<'p, 'a> {
    packer: &'p mut Packer<'a>,
    at: usize,
    count: u32,
}

impl Counted<'_, '_> {
    fn add(&mut self) -> Result<(), PackError> {
        self.count = self
            .count
            .checked_add(1)
            .ok_or_else(|| PackError("too many elements to pack".into()))?;
        Ok(())
    }

    fn end(self) {
        self.packer.write_count(self.at, self.count);
    }
}

/// 構造体の欄。欄の名前は、形の番号を決めるまで `Packer::key_names` に積む。
struct Fields<'p, 'a> {
    packer: &'p mut Packer<'a>,
    /// 形の番号を書く位置。
    at: usize,
    /// この構造体の欄の名前が `Packer::key_names` で始まる位置。
    start: usize,
    /// 欄の名前の番地から作るハッシュ。
    hash: u64,
}

impl Fields<'_, '_> {
    fn field<T: ?Sized + Serialize>(
        &mut self,
        key: &'static str,
        value: &T,
    ) -> Result<(), PackError> {
        self.hash = mix_shape_hash(self.hash, StaticText::of(key));
        self.packer.key_names.push(key);
        value.serialize(&mut *self.packer)
    }

    fn end(self) -> Result<(), PackError> {
        let packer = self.packer;
        let names = packer.key_names.get(self.start..).unwrap_or_default();
        let id = packer.sent.shape(self.hash, names)?;
        packer.key_names.truncate(self.start);
        if let Some(slot) = packer.out.get_mut(self.at..self.at + 2) {
            slot.copy_from_slice(&id.to_le_bytes());
        }
        Ok(())
    }
}

impl<'p, 'a> ser::Serializer for &'p mut Packer<'a> {
    type Ok = ();
    type Error = PackError;
    type SerializeSeq = Counted<'p, 'a>;
    type SerializeTuple = Counted<'p, 'a>;
    type SerializeTupleStruct = Counted<'p, 'a>;
    type SerializeTupleVariant = Counted<'p, 'a>;
    type SerializeMap = Counted<'p, 'a>;
    type SerializeStruct = Fields<'p, 'a>;
    type SerializeStructVariant = Fields<'p, 'a>;

    fn serialize_bool(self, value: bool) -> Result<(), PackError> {
        self.out.push(if value { TRUE } else { FALSE });
        Ok(())
    }

    fn serialize_i8(self, value: i8) -> Result<(), PackError> {
        self.serialize_i32(value.into())
    }

    fn serialize_i16(self, value: i16) -> Result<(), PackError> {
        self.serialize_i32(value.into())
    }

    fn serialize_i32(self, value: i32) -> Result<(), PackError> {
        match u8::try_from(value) {
            Ok(small) => {
                self.out.push(U8);
                self.out.push(small);
            }
            Err(_) => {
                self.out.push(I32);
                self.out.extend_from_slice(&value.to_le_bytes());
            }
        }
        Ok(())
    }

    fn serialize_i64(self, value: i64) -> Result<(), PackError> {
        if self.large_numbers_as_bigints {
            return self.put_text(BIGINT, &value.to_string());
        }
        // JS の Number.MIN_SAFE_INTEGER〜MAX_SAFE_INTEGER。
        const SAFE: i64 = (1 << 53) - 1;
        if !(-SAFE..=SAFE).contains(&value) {
            return Err(PackError(format!(
                "{value} can't be represented as a JavaScript number"
            )));
        }
        match i32::try_from(value) {
            Ok(small) => self.serialize_i32(small),
            // 範囲を上で見たので、f64 で丸まらない。
            Err(_) => self.serialize_f64(value as f64),
        }
    }

    fn serialize_i128(self, value: i128) -> Result<(), PackError> {
        self.put_text(BIGINT, &value.to_string())
    }

    fn serialize_u8(self, value: u8) -> Result<(), PackError> {
        self.out.push(U8);
        self.out.push(value);
        Ok(())
    }

    fn serialize_u16(self, value: u16) -> Result<(), PackError> {
        self.serialize_i32(value.into())
    }

    fn serialize_u32(self, value: u32) -> Result<(), PackError> {
        match i32::try_from(value) {
            Ok(small) => self.serialize_i32(small),
            Err(_) => self.serialize_f64(value.into()),
        }
    }

    fn serialize_u64(self, value: u64) -> Result<(), PackError> {
        if self.large_numbers_as_bigints {
            return self.put_text(BIGINT, &value.to_string());
        }
        const SAFE: u64 = (1 << 53) - 1;
        if value > SAFE {
            return Err(PackError(format!(
                "{value} can't be represented as a JavaScript number"
            )));
        }
        match i32::try_from(value) {
            Ok(small) => self.serialize_i32(small),
            Err(_) => self.serialize_f64(value as f64),
        }
    }

    fn serialize_u128(self, value: u128) -> Result<(), PackError> {
        self.put_text(BIGINT, &value.to_string())
    }

    fn serialize_f32(self, value: f32) -> Result<(), PackError> {
        self.serialize_f64(value.into())
    }

    fn serialize_f64(self, value: f64) -> Result<(), PackError> {
        self.out.push(F64);
        self.out.extend_from_slice(&value.to_le_bytes());
        Ok(())
    }

    fn serialize_char(self, value: char) -> Result<(), PackError> {
        self.serialize_str(value.encode_utf8(&mut [0; 4]))
    }

    fn serialize_str(self, value: &str) -> Result<(), PackError> {
        self.put_text(STR, value)
    }

    /// 文字列を作らずに、詰め先へ直接書く（`NodeId` が使う）。
    fn collect_str<T: ?Sized + fmt::Display>(self, value: &T) -> Result<(), PackError> {
        let at = self.begin_counted(STR);
        let start = self.out.len();
        write!(TextOut(&mut self.out), "{value}")
            .map_err(|_| PackError("a Display implementation returned an error".into()))?;
        let len = u32::try_from(self.out.len() - start)
            .map_err(|_| PackError("too long to pack".into()))?;
        self.write_count(at, len);
        Ok(())
    }

    fn serialize_bytes(self, value: &[u8]) -> Result<(), PackError> {
        self.out.push(BYTES);
        self.put_len(value.len())?;
        self.out.extend_from_slice(value);
        Ok(())
    }

    fn serialize_none(self) -> Result<(), PackError> {
        self.serialize_unit()
    }

    fn serialize_some<T: ?Sized + Serialize>(self, value: &T) -> Result<(), PackError> {
        value.serialize(self)
    }

    fn serialize_unit(self) -> Result<(), PackError> {
        self.out.push(if self.missing_as_null {
            NULL
        } else {
            UNDEFINED
        });
        Ok(())
    }

    fn serialize_unit_struct(self, _name: &'static str) -> Result<(), PackError> {
        self.serialize_unit()
    }

    fn serialize_unit_variant(
        self,
        _name: &'static str,
        _index: u32,
        variant: &'static str,
    ) -> Result<(), PackError> {
        self.name(variant)
    }

    fn serialize_newtype_struct<T: ?Sized + Serialize>(
        self,
        _name: &'static str,
        value: &T,
    ) -> Result<(), PackError> {
        value.serialize(self)
    }

    /// `{ 名前: 値 }`。
    fn serialize_newtype_variant<T: ?Sized + Serialize>(
        self,
        _name: &'static str,
        _index: u32,
        variant: &'static str,
        value: &T,
    ) -> Result<(), PackError> {
        let at = self.begin_counted(OBJECT);
        self.write_count(at, 1);
        self.name(variant)?;
        value.serialize(self)
    }

    fn serialize_seq(self, _len: Option<usize>) -> Result<Counted<'p, 'a>, PackError> {
        let at = self.begin_counted(ARRAY);
        Ok(Counted {
            packer: self,
            at,
            count: 0,
        })
    }

    fn serialize_tuple(self, len: usize) -> Result<Counted<'p, 'a>, PackError> {
        self.serialize_seq(Some(len))
    }

    fn serialize_tuple_struct(
        self,
        _name: &'static str,
        len: usize,
    ) -> Result<Counted<'p, 'a>, PackError> {
        self.serialize_seq(Some(len))
    }

    /// `{ 名前: [値, …] }`。
    fn serialize_tuple_variant(
        self,
        _name: &'static str,
        _index: u32,
        variant: &'static str,
        len: usize,
    ) -> Result<Counted<'p, 'a>, PackError> {
        let at = self.begin_counted(OBJECT);
        self.write_count(at, 1);
        self.name(variant)?;
        self.serialize_seq(Some(len))
    }

    fn serialize_map(self, _len: Option<usize>) -> Result<Counted<'p, 'a>, PackError> {
        let at = self.begin_counted(if self.maps_as_objects { OBJECT } else { MAP });
        Ok(Counted {
            packer: self,
            at,
            count: 0,
        })
    }

    fn serialize_struct(
        self,
        _name: &'static str,
        _len: usize,
    ) -> Result<Fields<'p, 'a>, PackError> {
        self.out.push(STRUCT);
        let at = self.out.len();
        self.out.extend_from_slice(&[0; 2]);
        let start = self.key_names.len();
        Ok(Fields {
            packer: self,
            at,
            start,
            hash: SHAPE_HASH_START,
        })
    }

    /// `{ 名前: { 欄: 値, … } }`。
    fn serialize_struct_variant(
        self,
        name: &'static str,
        _index: u32,
        variant: &'static str,
        len: usize,
    ) -> Result<Fields<'p, 'a>, PackError> {
        let at = self.begin_counted(OBJECT);
        self.write_count(at, 1);
        self.name(variant)?;
        self.serialize_struct(name, len)
    }
}

/// `fmt::Write` で詰め先へ書く。
struct TextOut<'o>(&'o mut Vec<u8>);

impl fmt::Write for TextOut<'_> {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        self.0.extend_from_slice(text.as_bytes());
        Ok(())
    }
}

impl ser::SerializeSeq for Counted<'_, '_> {
    type Ok = ();
    type Error = PackError;

    fn serialize_element<T: ?Sized + Serialize>(&mut self, value: &T) -> Result<(), PackError> {
        self.add()?;
        value.serialize(&mut *self.packer)
    }

    fn end(self) -> Result<(), PackError> {
        Counted::end(self);
        Ok(())
    }
}

impl ser::SerializeTuple for Counted<'_, '_> {
    type Ok = ();
    type Error = PackError;

    fn serialize_element<T: ?Sized + Serialize>(&mut self, value: &T) -> Result<(), PackError> {
        ser::SerializeSeq::serialize_element(self, value)
    }

    fn end(self) -> Result<(), PackError> {
        ser::SerializeSeq::end(self)
    }
}

impl ser::SerializeTupleStruct for Counted<'_, '_> {
    type Ok = ();
    type Error = PackError;

    fn serialize_field<T: ?Sized + Serialize>(&mut self, value: &T) -> Result<(), PackError> {
        ser::SerializeSeq::serialize_element(self, value)
    }

    fn end(self) -> Result<(), PackError> {
        ser::SerializeSeq::end(self)
    }
}

impl ser::SerializeTupleVariant for Counted<'_, '_> {
    type Ok = ();
    type Error = PackError;

    fn serialize_field<T: ?Sized + Serialize>(&mut self, value: &T) -> Result<(), PackError> {
        ser::SerializeSeq::serialize_element(self, value)
    }

    fn end(self) -> Result<(), PackError> {
        ser::SerializeSeq::end(self)
    }
}

impl ser::SerializeMap for Counted<'_, '_> {
    type Ok = ();
    type Error = PackError;

    fn serialize_key<T: ?Sized + Serialize>(&mut self, key: &T) -> Result<(), PackError> {
        self.add()?;
        let at = self.packer.out.len();
        key.serialize(&mut *self.packer)?;
        // 素のオブジェクトの鍵は文字列だけ（serde-wasm-bindgen と同じ）。列挙の名前も文字列になる。
        let is_text = matches!(self.packer.out.get(at), Some(&STR | &NAME_REF | &NAME_DEF));
        if self.packer.maps_as_objects && !is_text {
            return Err(PackError(
                "Map key is not a string and cannot be an object key".into(),
            ));
        }
        Ok(())
    }

    fn serialize_value<T: ?Sized + Serialize>(&mut self, value: &T) -> Result<(), PackError> {
        value.serialize(&mut *self.packer)
    }

    fn end(self) -> Result<(), PackError> {
        Counted::end(self);
        Ok(())
    }
}

impl ser::SerializeStruct for Fields<'_, '_> {
    type Ok = ();
    type Error = PackError;

    fn serialize_field<T: ?Sized + Serialize>(
        &mut self,
        key: &'static str,
        value: &T,
    ) -> Result<(), PackError> {
        self.field(key, value)
    }

    fn end(self) -> Result<(), PackError> {
        Fields::end(self)
    }
}

impl ser::SerializeStructVariant for Fields<'_, '_> {
    type Ok = ();
    type Error = PackError;

    fn serialize_field<T: ?Sized + Serialize>(
        &mut self,
        key: &'static str,
        value: &T,
    ) -> Result<(), PackError> {
        self.field(key, value)
    }

    fn end(self) -> Result<(), PackError> {
        Fields::end(self)
    }
}

/// `value` を JS の値にする。値と失敗の文言は tsify の `Ts::from_rust` と同じ。
///
/// # Errors
///
/// JS の値にできないとき（JS の数にできない整数、素のオブジェクトの鍵にできない鍵）。
pub(crate) fn to_js<T: Tsify + Serialize>(value: &T) -> Result<Ts<T>, JsError> {
    SENT.with(|sent| {
        let mut sent = sent.borrow_mut();
        let mut packer = Packer::new::<T>(&mut sent);
        let result = match value.serialize(&mut packer) {
            Ok(()) => packer.unpack(None).map_err(|thrown| unpack_error(&thrown)),
            Err(error) => Err(serialize_error::<T>(&error)),
        };
        packer.finish(result.is_err());
        result.map(Ts::new_unchecked)
    })
}

/// 並び `items` を、要素を [`CHUNK`] 個ずつ詰めて JS の配列にする。要素は、`T` の [`to_js`] と同じ値になる。
///
/// # Errors
///
/// 要素のどれかを JS の値にできないとき。
pub(crate) fn seq_to_js<T: Tsify, V: Serialize>(
    items: impl IntoIterator<Item = V>,
) -> Result<JsValue, JsError> {
    SENT.with(|sent| {
        let mut sent = sent.borrow_mut();
        let mut packer = Packer::new::<T>(&mut sent);
        let result = pack_in_chunks::<T, V>(&mut packer, items.into_iter());
        packer.finish(result.is_err());
        result
    })
}

fn pack_in_chunks<T, V: Serialize>(
    packer: &mut Packer<'_>,
    mut items: impl Iterator<Item = V>,
) -> Result<JsValue, JsError> {
    let mut target: Option<JsValue> = None;
    loop {
        packer.out.clear();
        let at = packer.begin_counted(ARRAY);
        let mut count: u32 = 0;
        let mut ended = true;
        for item in items.by_ref() {
            item.serialize(&mut *packer)
                .map_err(|error| serialize_error::<T>(&error))?;
            count += 1;
            if count as usize == CHUNK {
                ended = false;
                break;
            }
        }
        packer.write_count(at, count);
        let appended = packer
            .unpack(Some(target.as_ref().unwrap_or(&JsValue::UNDEFINED)))
            .map_err(|thrown| unpack_error(&thrown))?;
        target = Some(appended);
        if ended {
            return Ok(target.unwrap_or(JsValue::UNDEFINED));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oxshogi::{Color, Move, MoveFrom, PieceType, Square};

    fn packed<T: Tsify, V: Serialize + ?Sized>(
        sent: &mut Sent,
        value: &V,
    ) -> Result<Vec<u8>, PackError> {
        let mut packer = Packer::new::<T>(sent);
        let result = value.serialize(&mut packer).map(|()| packer.out.clone());
        packer.finish(result.is_err());
        result
    }

    #[derive(serde::Serialize)]
    struct Pair {
        file: u8,
        rank: u8,
    }

    #[derive(serde::Serialize)]
    struct Other {
        rank: u8,
        file: u8,
    }

    fn shape_id(bytes: &[u8]) -> Option<u16> {
        match bytes {
            [STRUCT, low, high, ..] => Some(u16::from_le_bytes([*low, *high])),
            _ => None,
        }
    }

    #[test]
    fn the_same_fields_get_the_same_shape_and_other_fields_another() {
        let mut sent = Sent::default();
        let first = packed::<Square, _>(&mut sent, &Pair { file: 1, rank: 2 }).ok();
        let again = packed::<Square, _>(&mut sent, &Pair { file: 3, rank: 4 }).ok();
        let other = packed::<Square, _>(&mut sent, &Other { rank: 5, file: 6 }).ok();
        let first = first.as_deref().and_then(shape_id);
        assert_eq!(first, again.as_deref().and_then(shape_id));
        assert_ne!(first, other.as_deref().and_then(shape_id));
        assert_eq!(sent.shape_keys.len(), 2);
    }

    #[test]
    fn a_name_is_sent_as_text_once_and_then_as_a_number() {
        let mut sent = Sent::default();
        let first = packed::<Color, _>(&mut sent, &Color::Black).unwrap_or_default();
        let again = packed::<Color, _>(&mut sent, &Color::Black).unwrap_or_default();
        assert_eq!(first.first(), Some(&NAME_DEF));
        assert_eq!(again, [NAME_REF, 0, 0]);
    }

    #[test]
    fn a_number_javascript_cannot_hold_fails_with_the_message_of_serde_wasm_bindgen() {
        let mut sent = Sent::default();
        let error = packed::<Square, _>(&mut sent, &[1u64 << 53]).err();
        assert_eq!(
            error.map(|error| error.0),
            Some("9007199254740992 can't be represented as a JavaScript number".to_string())
        );
        let fits = packed::<Square, _>(&mut sent, &[(1u64 << 53) - 1, 0]);
        assert!(fits.is_ok());
    }

    #[test]
    fn a_failure_forgets_every_definition_sent_before() {
        let mut sent = Sent::default();
        let played = Move::new(
            MoveFrom::Square(Square::new(7, 7)),
            Square::new(7, 6),
            false,
            Color::Black,
            PieceType::Pawn,
            None,
        );
        assert!(packed::<Move, _>(&mut sent, &played).is_ok());
        assert!(!sent.shape_keys.is_empty());
        assert!(!sent.names.is_empty());
        let failed = packed::<Move, _>(&mut sent, &(played, u64::MAX));
        assert!(failed.is_err());
        assert!(sent.shape_keys.is_empty());
        assert!(sent.names.is_empty());
        assert!(sent.shape_slots.iter().all(Option::is_none));
        // 忘れた後は、形も名前も定義から送り直す。
        let again = packed::<Move, _>(&mut sent, &played).unwrap_or_default();
        assert!(again.contains(&NAME_DEF));
        assert!(!sent.shape_defs.is_empty());
    }

    #[test]
    fn a_map_key_that_is_not_text_fails_only_for_plain_objects() {
        use std::collections::BTreeMap;
        let numbered = BTreeMap::from([(1u8, 2u8)]);
        let mut sent = Sent::default();
        // NodeView は素のオブジェクトで書く（hashmap_as_object）。
        let as_object = packed::<crate::values::NodeView, _>(&mut sent, &numbered).err();
        assert_eq!(
            as_object.map(|error| error.0),
            Some("Map key is not a string and cannot be an object key".to_string())
        );
        let as_map = packed::<Square, _>(&mut sent, &numbered).ok();
        assert_eq!(as_map.as_deref().and_then(<[u8]>::first), Some(&MAP));
    }
}
