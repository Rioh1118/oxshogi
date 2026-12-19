//! Protocol Buffers の符号化の読み書き。`.sbk` が使う形（varint・64 ビット・長さ付き・32 ビット）だけを扱う。

/// 欄の値。
pub(super) enum Value<'a> {
    Varint(u64),
    Fixed64,
    Bytes(&'a [u8]),
    Fixed32,
}

/// 読んだ欄。位置はどれもファイルの中のバイトの位置。
pub(super) struct Field<'a> {
    pub(super) number: u32,
    pub(super) value: Value<'a>,
    /// 欄が始まる位置。
    pub(super) offset: u64,
    /// 値が始まる位置。長さ付きの欄なら、長さの後ろの中身の位置。
    pub(super) value_offset: u64,
}

impl Field<'_> {
    /// varint の値を int32 として読む（Protocol Buffers は負の int32 を 64 ビットに広げて書き、読む側は下の 32 ビットを取る）。
    pub(super) fn int32(&self) -> Option<i32> {
        match self.value {
            Value::Varint(value) => Some(value as u32 as i32),
            _ => None,
        }
    }
}

/// 1つのメッセージの欄を前から読む。壊れていれば、壊れた所の位置を `Err` で返して止まる。
pub(super) struct Fields<'a> {
    bytes: &'a [u8],
    at: usize,
    /// `bytes` の先頭のファイルの中の位置。
    base: u64,
    broken: bool,
}

impl<'a> Fields<'a> {
    pub(super) fn new(bytes: &'a [u8], base: u64) -> Self {
        Self {
            bytes,
            at: 0,
            base,
            broken: false,
        }
    }

    /// 今の位置のファイルの中の位置。
    fn file_offset(&self) -> u64 {
        self.base + self.at as u64
    }

    fn varint(&mut self) -> Option<u64> {
        let mut value = 0u64;
        for shift in (0..64).step_by(7) {
            let byte = *self.bytes.get(self.at)?;
            self.at += 1;
            value |= u64::from(byte & 0x7f) << shift;
            if byte & 0x80 == 0 {
                return Some(value);
            }
        }
        None
    }

    fn take(&mut self, len: usize) -> Option<&'a [u8]> {
        let end = self.at.checked_add(len)?;
        let taken = self.bytes.get(self.at..end)?;
        self.at = end;
        Some(taken)
    }

    fn field(&mut self) -> Option<Field<'a>> {
        let offset = self.file_offset();
        let tag = self.varint()?;
        let number = u32::try_from(tag >> 3).ok().filter(|number| *number > 0)?;
        let mut value_offset = self.file_offset();
        let value = match tag & 7 {
            0 => Value::Varint(self.varint()?),
            1 => {
                self.take(8)?;
                Value::Fixed64
            }
            2 => {
                let len = usize::try_from(self.varint()?).ok()?;
                value_offset = self.file_offset();
                Value::Bytes(self.take(len)?)
            }
            5 => {
                self.take(4)?;
                Value::Fixed32
            }
            _ => return None,
        };
        Some(Field {
            number,
            value,
            offset,
            value_offset,
        })
    }
}

impl<'a> Iterator for Fields<'a> {
    type Item = Result<Field<'a>, u64>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.broken || self.at >= self.bytes.len() {
            return None;
        }
        let start = self.file_offset();
        let field = self.field();
        if field.is_none() {
            self.broken = true;
        }
        Some(field.ok_or(start))
    }
}

/// メッセージを書く先。
#[derive(Default)]
pub(super) struct Message(Vec<u8>);

impl Message {
    pub(super) fn into_bytes(self) -> Vec<u8> {
        self.0
    }

    fn varint(&mut self, mut value: u64) {
        while value >= 0x80 {
            self.0.push((value as u8 & 0x7f) | 0x80);
            value >>= 7;
        }
        self.0.push(value as u8);
    }

    fn tag(&mut self, number: u32, wire_type: u8) {
        self.varint((u64::from(number) << 3) | u64::from(wire_type));
    }

    /// int32 の欄。負の値は 64 ビットに広げて書く（10 バイトになる）。
    pub(super) fn int32(&mut self, number: u32, value: i32) {
        self.tag(number, 0);
        self.varint(i64::from(value) as u64);
    }

    pub(super) fn uint(&mut self, number: u32, value: u64) {
        self.tag(number, 0);
        self.varint(value);
    }

    pub(super) fn bytes(&mut self, number: u32, bytes: &[u8]) {
        self.tag(number, 2);
        self.varint(bytes.len() as u64);
        self.0.extend_from_slice(bytes);
    }
}
