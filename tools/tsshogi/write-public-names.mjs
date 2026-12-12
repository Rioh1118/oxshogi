// tsshogi の型定義から公開の名前を抜き、tools/tsshogi/public-names.tsv に書く。
// cargo test（tools/repo-check の tests/parity.rs）はこの一覧を Node なしで読み、docs/parity.md の表と突き合わせる。
// 中身まで並べる型の範囲と理由は docs/decisions.md の判断ログ。

import { writeFileSync } from "node:fs";
import { dirname, join, relative, sep } from "node:path";
import { fileURLToPath } from "node:url";
import ts from "typescript";

const here = dirname(fileURLToPath(import.meta.url));
const typesRoot = join(here, "node_modules", "tsshogi", "dist", "cjs");
const entry = join(typesRoot, "index.d.ts");
const output = join(here, "public-names.tsv");

const program = ts.createProgram([entry], { noEmit: true, types: [] });
const checker = program.getTypeChecker();
const entryFile = program.getSourceFile(entry);
if (!entryFile) {
  throw new Error(`型定義の入口が無い: ${entry}`);
}
const entrySymbol = checker.getSymbolAtLocation(entryFile);
if (!entrySymbol) {
  throw new Error(`型定義の入口がモジュールではない: ${entry}`);
}

function moduleOf(declaration) {
  return relative(typesRoot, declaration.getSourceFile().fileName)
    .replace(/\.d\.ts$/, "")
    .split(sep)
    .join("/");
}

function kindOf(declaration) {
  switch (declaration.kind) {
    case ts.SyntaxKind.ClassDeclaration:
      return "class";
    case ts.SyntaxKind.InterfaceDeclaration:
      return "interface";
    case ts.SyntaxKind.EnumDeclaration:
      return "enum";
    case ts.SyntaxKind.TypeAliasDeclaration:
      return "type";
    case ts.SyntaxKind.FunctionDeclaration:
      return "function";
    case ts.SyntaxKind.VariableDeclaration:
      return "const";
    default:
      throw new Error(`知らない種類の宣言: ${ts.SyntaxKind[declaration.kind]}`);
  }
}

function memberKindOf(declaration) {
  switch (declaration.kind) {
    case ts.SyntaxKind.Constructor:
      return "constructor";
    case ts.SyntaxKind.MethodDeclaration:
    case ts.SyntaxKind.MethodSignature:
      return "method";
    case ts.SyntaxKind.GetAccessor:
      return "getter";
    case ts.SyntaxKind.SetAccessor:
      return "setter";
    case ts.SyntaxKind.PropertyDeclaration:
    case ts.SyntaxKind.PropertySignature:
      return "property";
    default:
      throw new Error(`知らない種類のメンバー: ${ts.SyntaxKind[declaration.kind]}`);
  }
}

function hasModifier(declaration, kind) {
  return (ts.getCombinedModifierFlags(declaration) & kind) !== 0;
}

// getter と setter が両方あるなら、両方を種類に書く。overload は宣言が複数あっても1つの名前にする。
function memberEntry(owner, symbol) {
  const declarations = symbol.getDeclarations() ?? [];
  const isStatic = declarations.some((d) => hasModifier(d, ts.ModifierFlags.Static));
  const kinds = [...new Set(declarations.map(memberKindOf))].sort();
  const readonly = declarations.every(
    (d) => memberKindOf(d) !== "property" || hasModifier(d, ts.ModifierFlags.Readonly),
  );
  let kind = kinds.join("+");
  if (kind === "property" && readonly) {
    kind = "readonly property";
  }
  const prefix = isStatic ? "static " : "";
  return { name: `${prefix}${owner}.${symbol.name}`, kind };
}

function isPublicMember(symbol) {
  return (symbol.getDeclarations() ?? []).every(
    (d) =>
      !hasModifier(d, ts.ModifierFlags.Private) &&
      !hasModifier(d, ts.ModifierFlags.Protected) &&
      !(d.name && ts.isPrivateIdentifier(d.name)),
  );
}

// 継承したメンバー（Error の message など）は並べない。
// コンストラクタを書いていないクラスも `new X()` で作れるので、既定のコンストラクタを並べる。
function classMembers(name, declaration) {
  const members = [];
  if (!declaration.members.some((member) => member.kind === ts.SyntaxKind.Constructor)) {
    members.push({ name: `${name}.constructor`, kind: "constructor" });
  }
  for (const member of declaration.members) {
    if (member.kind === ts.SyntaxKind.Constructor) {
      if (!hasModifier(member, ts.ModifierFlags.Private)) {
        members.push({ name: `${name}.constructor`, kind: "constructor" });
      }
      continue;
    }
    if (ts.isIndexSignatureDeclaration(member) || ts.isClassStaticBlockDeclaration(member)) {
      continue;
    }
    const symbol = checker.getSymbolAtLocation(member.name);
    if (!symbol || !isPublicMember(symbol)) {
      continue;
    }
    const memberEntryValue = memberEntry(name, symbol);
    if (!members.some((m) => m.name === memberEntryValue.name)) {
      members.push(memberEntryValue);
    }
  }
  return members;
}

// 継承した interface のメンバーも並べる（`Node` は `ImmutableNode` の中身も持つ）。
function interfaceMembers(name, symbol) {
  const type = checker.getDeclaredTypeOfSymbol(symbol);
  return checker
    .getPropertiesOfType(type)
    .filter(isPublicMember)
    .map((property) => memberEntry(name, property));
}

function extendsError(declaration) {
  return (declaration.heritageClauses ?? []).some((clause) =>
    clause.types.some((t) => t.expression.getText() === "Error"),
  );
}

const exports = checker.getExportsOfModule(entrySymbol).map((exported) => {
  const symbol =
    exported.flags & ts.SymbolFlags.Alias ? checker.getAliasedSymbol(exported) : exported;
  const declaration = symbol.getDeclarations()?.[0];
  if (!declaration) {
    throw new Error(`宣言の無い公開の名前: ${exported.name}`);
  }
  return {
    module: moduleOf(declaration),
    name: exported.name,
    kind: kindOf(declaration),
    symbol,
    declaration,
  };
});

const byName = new Map(exports.map((e) => [e.name, e]));

function membersOf(e) {
  if (e.kind === "class") {
    return classMembers(e.name, e.declaration);
  }
  return interfaceMembers(e.name, e.symbol);
}

// 中身まで並べるのは、Error を継承しないクラスと、同じ中身の型が別に無い interface。
// `ImmutableX` は、`X` が同じ名前のメンバーを全部持つなら並べない。持たないなら止めて、範囲を決め直す。
function expands(e) {
  if (e.kind === "class") {
    return !extendsError(e.declaration);
  }
  if (e.kind !== "interface") {
    return false;
  }
  const mutable = e.name.startsWith("Immutable") ? byName.get(e.name.slice("Immutable".length)) : undefined;
  if (!mutable) {
    return true;
  }
  const owned = new Set(membersOf(mutable).map((m) => m.name.replace(/^.*?\./, "")));
  const missing = membersOf(e)
    .map((m) => m.name.replace(/^.*?\./, ""))
    .filter((member) => !owned.has(member));
  if (missing.length > 0) {
    throw new Error(`${e.name} にあって ${mutable.name} に無いメンバー: ${missing.join(", ")}`);
  }
  return false;
}

// モジュールは index の export の順、名前はモジュールの中の宣言の順に並べる。
const moduleOrder = [...new Set(exports.map((e) => e.module))];
const position = (e) => e.declaration.getStart();
const sorted = [...exports].sort(
  (a, b) => moduleOrder.indexOf(a.module) - moduleOrder.indexOf(b.module) || position(a) - position(b),
);

const lines = ["module\tname\tkind"];
for (const e of sorted) {
  lines.push(`${e.module}\t${e.name}\t${e.kind}`);
  if (expands(e)) {
    for (const member of membersOf(e)) {
      lines.push(`${e.module}\t${member.name}\t${member.kind}`);
    }
  }
}

const tsshogiVersion = JSON.parse(
  ts.sys.readFile(join(here, "node_modules", "tsshogi", "package.json")),
).version;
writeFileSync(output, `# tsshogi ${tsshogiVersion}\n${lines.join("\n")}\n`);
console.log(`${lines.length - 1} names -> ${relative(join(here, "..", ".."), output)}`);
