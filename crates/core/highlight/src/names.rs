//! 코드 블록 언어 이름·별칭·확장자 → 정의 이름(`defs/<정의 이름>.json`).
//!
//! 델파이 정의 이름은 `Free Pascal`·`HTML with Scripts`·`SQL - PostgreSQL` 같은 표시 이름이라
//! Markdown 펜스(```` ```py ````)나 파일 확장자로 찾으려면 이 표가 필요하다. 마크다운 정의
//! (`Markdown.json`)가 쓰던 펜스 별칭 99개를 모두 담고 흔한 별칭을 더했다.

/// (정의 이름, 별칭들, 확장자들). 별칭·확장자는 소문자, 확장자는 점 없이.
pub(crate) const TABLE: &[(&str, &[&str], &[&str])] = &[
    ("ABAP", &["abap"], &["abap"]),
    ("ActionScript", &["actionscript", "actionscript3", "as3"], &["as"]),
    ("Ada", &["ada"], &["ada", "adb", "ads"]),
    ("Apex", &["apex"], &["apex", "trigger"]),
    ("Arduino", &["arduino", "ino"], &["ino", "pde"]),
    ("ASP", &["asp", "classic-asp"], &["asp", "asa"]),
    ("Assembler - 6502", &["6502", "asm6502", "6502asm"], &["a65", "s65"]),
    ("Assembler - 68HC11", &["68hc11", "asm68hc11", "hc11"], &["68hc11"]),
    ("Assembler - x86", &["asm", "nasm", "x86asm", "masm", "assembly", "x86", "tasm"], &["asm", "nasm", "s"]),
    ("AutoHotkey", &["autohotkey", "ahk"], &["ahk"]),
    ("AutoIt v3", &["autoit", "autoit3", "au3"], &["au3"]),
    ("AWK", &["awk", "gawk", "nawk"], &["awk"]),
    ("Bash", &["bash", "sh", "shell", "zsh", "ksh", "console", "shell-session", "shellscript"], &["sh", "bash", "zsh", "ksh"]),
    ("Batch", &["bat", "batch", "cmd", "dos", "batchfile"], &["bat", "cmd"]),
    ("C", &["c", "h"], &["c", "h"]),
    ("C#", &["csharp", "cs", "c#", "dotnet"], &["cs", "csx"]),
    ("C++", &["cpp", "c++", "cc", "cxx", "hpp", "hxx", "hh", "h++"], &["cpp", "cc", "cxx", "c++", "hpp", "hh", "hxx", "h++", "ipp"]),
    ("Carbon", &["carbon"], &["carbon"]),
    ("Chapel", &["chapel", "chpl"], &["chpl"]),
    ("Clojure", &["clojure", "clj", "cljs", "cljc", "edn"], &["clj", "cljs", "cljc", "edn"]),
    ("CMake", &["cmake"], &["cmake"]),
    ("Cobol", &["cobol", "cbl", "cob"], &["cbl", "cob", "cpy"]),
    ("CoffeeScript", &["coffeescript", "coffee"], &["coffee"]),
    ("Command File", &["commandfile", "command-file"], &[]),
    ("Component Pascal", &["componentpascal", "component-pascal"], &["cp"]),
    ("CSS", &["css", "scss", "less"], &["css", "scss", "less"]),
    ("D", &["d", "dlang"], &["d", "di"]),
    ("Dart", &["dart"], &["dart"]),
    ("Delphi Form Module", &["dfm", "lfm", "fmx"], &["dfm", "lfm", "fmx"]),
    ("Diff", &["diff", "patch", "udiff"], &["diff", "patch"]),
    ("Dockerfile", &["dockerfile", "docker", "containerfile"], &["dockerfile"]),
    ("DWScript", &["dwscript", "dws"], &["dws"]),
    ("EBNF", &["ebnf", "bnf"], &["ebnf", "bnf"]),
    ("Eiffel", &["eiffel"], &["e"]),
    ("Elixir", &["elixir", "ex", "exs"], &["ex", "exs"]),
    ("Elm", &["elm"], &["elm"]),
    ("Erlang", &["erlang", "erl", "hrl"], &["erl", "hrl"]),
    ("Euphoria", &["euphoria", "eu"], &["eu", "ew", "exw"]),
    ("F#", &["fsharp", "fs", "f#", "fsx", "fsi"], &["fs", "fsx", "fsi"]),
    ("Fortran", &["fortran", "f90", "f95", "f03", "f08", "f77", "for"], &["f", "for", "f77", "f90", "f95", "f03", "f08"]),
    ("Free Pascal", &["freepascal", "fpc", "lazarus"], &["pp", "lpr"]),
    ("FreeBASIC", &["freebasic", "fb"], &["bi"]),
    ("G-code", &["gcode", "g-code", "nc", "ngc"], &["gcode", "nc", "ngc"]),
    ("G#", &["gsharp", "g#"], &["gs"]),
    ("GDScript", &["gdscript", "gd", "godot"], &["gd"]),
    ("Git", &["gitignore", "ignore", "git"], &["gitignore", "dockerignore", "npmignore"]),
    ("GLSL", &["glsl", "vert", "frag", "geom", "comp", "shader"], &["glsl", "vert", "frag", "geom", "comp", "tesc", "tese"]),
    ("Go", &["go", "golang"], &["go"]),
    ("Gravity", &["gravity"], &["gravity"]),
    ("Groovy", &["groovy", "gradle", "gvy"], &["groovy", "gradle", "gvy"]),
    ("Hack", &["hack"], &["hack", "hhi"]),
    ("Haskell", &["haskell", "hs", "lhs"], &["hs", "lhs"]),
    ("HTML with Scripts", &["html", "htm", "html5", "vue"], &["html", "htm", "shtml"]),
    ("HTTP", &["http", "https", "rest", "restclient"], &["http", "rest"]),
    ("INI", &["ini", "cfg", "conf", "properties", "dosini", "editorconfig", "gitconfig"], &["ini", "cfg", "conf", "properties", "editorconfig"]),
    ("Inno Setup", &["innosetup", "inno", "iss"], &["iss"]),
    ("Java", &["java"], &["java"]),
    ("JavaScript", &["javascript", "js", "jsx", "mjs", "cjs", "node", "ecmascript"], &["js", "jsx", "mjs", "cjs"]),
    ("JSON", &["json", "jsonc", "jsonl", "ndjson", "geojson", "webmanifest"], &["json", "jsonc", "jsonl", "ndjson", "geojson"]),
    ("JSON5", &["json5"], &["json5"]),
    ("Julia", &["julia", "jl"], &["jl"]),
    ("Kotlin", &["kotlin", "kt", "kts"], &["kt", "kts"]),
    ("LaTex", &["latex", "tex", "ltx", "context"], &["tex", "ltx", "sty"]),
    ("Lisp", &["lisp", "elisp", "emacs-lisp", "common-lisp", "cl", "lsp", "el"], &["lisp", "lsp", "el", "cl"]),
    ("Log file", &["log", "logfile", "logs"], &["log"]),
    ("Lua", &["lua"], &["lua"]),
    ("Makefile", &["makefile", "make", "mk", "mak", "bsdmake"], &["mk", "mak"]),
    ("Markdown", &["markdown", "md", "mdown", "mkd", "mdx"], &["md", "markdown", "mdown", "mkd"]),
    ("MATLAB", &["matlab", "octave"], &[]),
    ("MIME", &["mime", "eml", "email", "mbox"], &["eml", "mime", "mbox"]),
    ("Modula-2", &["modula2", "modula-2"], &["mod", "def"]),
    ("Modula-3", &["modula3", "modula-3", "m3", "i3"], &["m3", "i3"]),
    ("Nginx", &["nginx", "nginxconf"], &[]),
    ("Nim", &["nim", "nims", "nimble"], &["nim", "nims", "nimble"]),
    ("NSIS", &["nsis", "nsi", "nsh"], &["nsi", "nsh"]),
    ("Objeck", &["objeck"], &["obs"]),
    ("Object Pascal", &["pascal", "delphi", "objectpascal", "object-pascal", "pas", "dpr", "dpk"], &["pas", "dpr", "dpk", "inc"]),
    ("Objective-C", &["objc", "objectivec", "objective-c", "obj-c"], &["m"]),
    ("Objective-C++", &["objcpp", "objc++", "objectivecpp", "objective-c++", "mm"], &["mm"]),
    ("OCaml", &["ocaml", "ml", "mli"], &["ml", "mli"]),
    ("Odin", &["odin"], &["odin"]),
    ("Perl", &["perl", "pl", "pm", "perl5"], &["pl", "pm", "t"]),
    ("PHP", &["php", "php3", "php4", "php5", "php7", "php8", "phtml"], &["php", "phtml", "php3", "php4", "php5"]),
    ("PowerShell", &["powershell", "ps1", "ps", "pwsh", "psm1", "psd1", "posh"], &["ps1", "psm1", "psd1"]),
    ("PureBasic", &["purebasic", "pb", "pbi"], &["pb", "pbi"]),
    ("Python", &["python", "py", "python3", "py3", "pyw", "pyi", "gyp", "sage"], &["py", "pyw", "pyi"]),
    ("R", &["r", "rscript", "splus"], &["r"]),
    ("Racket", &["racket", "rkt", "scheme", "scm"], &["rkt", "scm", "ss"]),
    ("Red", &["red", "reds", "rebol"], &["red", "reds"]),
    ("Registry", &["registry", "reg", "regedit"], &["reg"]),
    ("Rich Text Format", &["rtf", "richtext"], &["rtf"]),
    ("Ruby", &["ruby", "rb", "gemspec", "rake", "rakefile"], &["rb", "rake", "gemspec"]),
    ("Rust", &["rust", "rs"], &["rs"]),
    ("Scala", &["scala", "sc", "sbt"], &["scala", "sc", "sbt"]),
    ("Solidity", &["solidity", "sol"], &["sol"]),
    ("SQL - Firebird", &["firebird", "fbsql"], &[]),
    ("SQL - Informix", &["informix"], &[]),
    ("SQL - InterBase", &["interbase"], &[]),
    ("SQL - MariaDB", &["mariadb"], &[]),
    ("SQL - MySQL", &["mysql"], &[]),
    ("SQL - Oracle", &["plsql", "pl/sql", "oracle", "oraclesql"], &["pls", "pks", "pkb"]),
    ("SQL - PostgreSQL", &["postgres", "postgresql", "pgsql", "psql", "plpgsql"], &["pgsql"]),
    ("SQL - SQLite", &["sqlite", "sqlite3"], &[]),
    ("SQL - Standard", &["sql", "ansisql", "ddl", "dml"], &["sql", "ddl"]),
    ("SQL - Sybase", &["sybase"], &[]),
    ("SQL - Transact", &["tsql", "t-sql", "mssql", "sqlserver", "transact-sql"], &[]),
    ("Structured Text", &["structuredtext", "structured-text", "st", "iec61131", "scl"], &["st", "scl"]),
    ("Swift", &["swift"], &["swift"]),
    ("TclTk", &["tcl", "tk", "tcltk"], &["tcl", "tk"]),
    ("Text", &["text", "txt", "plain", "plaintext"], &["txt"]),
    ("Text Simple", &["textsimple", "text-simple"], &[]),
    ("TOML", &["toml"], &["toml"]),
    ("TypeScript", &["typescript", "ts", "tsx", "mts", "cts"], &["ts", "tsx", "mts", "cts"]),
    ("UnrealScript", &["unrealscript", "uc", "uscript"], &["uc"]),
    ("V", &["v", "vlang"], &["v"]),
    ("VBScript", &["vbscript", "vbs"], &["vbs"]),
    ("Verse", &["verse"], &["verse"]),
    ("Visual Basic", &["vb", "vbnet", "vb.net", "visualbasic", "vba", "vb6", "bas"], &["vb", "bas", "vba"]),
    ("Visual FoxPro", &["foxpro", "vfp", "visualfoxpro"], &["prg"]),
    ("VRCalc++", &["vrcalc", "vrcalc++"], &[]),
    ("VTL", &["vtl", "velocity"], &["vm", "vtl"]),
    ("XML", &["xml", "xsd", "svg", "xhtml", "mybatis", "plist", "rss", "atom", "xaml", "wsdl", "csproj"], &["xml", "xsd", "svg", "xhtml", "xaml", "wsdl", "plist", "csproj", "vbproj", "dproj", "config"]),
    ("XSL", &["xsl", "xslt"], &["xsl", "xslt"]),
    ("YAML", &["yaml", "yml"], &["yaml", "yml"]),
    ("Zig", &["zig"], &["zig"]),
];

/// 확장자 없이 파일 이름 자체로 아는 것(소문자).
const FILE_NAMES: &[(&str, &str)] = &[
    ("dockerfile", "Dockerfile"),
    ("containerfile", "Dockerfile"),
    ("makefile", "Makefile"),
    ("gnumakefile", "Makefile"),
    ("cmakelists.txt", "CMake"),
    ("nginx.conf", "Nginx"),
    (".gitignore", "Git"),
    ("rakefile", "Ruby"),
    ("gemfile", "Ruby"),
];

/// 펜스 info string 의 첫 낱말(소문자): `{.python title=x}` → `python`, `sql,ignore` → `sql`,
/// `language-js` → `js`.
pub fn fence_word(raw: &str) -> String {
    let word = raw.trim().trim_start_matches('{').trim_start_matches('.');
    let word = word
        .split(|c: char| c.is_whitespace() || matches!(c, '{' | '}' | ',' | ';'))
        .next()
        .unwrap_or("");
    let word = word.strip_prefix("language-").unwrap_or(word);
    word.to_lowercase()
}

/// 코드 블록 언어(펜스 info string, 정의 이름, 별칭, 확장자) → 정의 이름.
///
/// 찾는 차례: 정의 이름(대소문자 무시) → 별칭 → 확장자(`.py` 도). 모르면 `None`.
pub fn resolve(lang: &str) -> Option<&'static str> {
    let raw = lang.trim();
    if raw.is_empty() {
        return None;
    }
    if let Some((name, _, _)) = TABLE.iter().find(|(n, _, _)| n.eq_ignore_ascii_case(raw)) {
        return Some(name);
    }
    let word = fence_word(raw);
    if word.is_empty() {
        return None;
    }
    if let Some((name, _, _)) = TABLE.iter().find(|(n, _, _)| n.eq_ignore_ascii_case(&word)) {
        return Some(name);
    }
    if let Some((name, _, _)) = TABLE.iter().find(|(_, aliases, _)| aliases.contains(&word.as_str())) {
        return Some(name);
    }
    let ext = word.trim_start_matches('.');
    TABLE.iter().find(|(_, _, exts)| exts.contains(&ext)).map(|(n, _, _)| *n)
}

/// 파일 경로 → 정의 이름(파일 이름 → 확장자).
pub fn resolve_path(path: &str) -> Option<&'static str> {
    let file = path.rsplit(['/', '\\']).next().unwrap_or(path).to_lowercase();
    if let Some((_, name)) = FILE_NAMES.iter().find(|(f, _)| *f == file) {
        return Some(name);
    }
    let (_, ext) = file.rsplit_once('.')?;
    TABLE.iter().find(|(_, _, exts)| exts.contains(&ext)).map(|(n, _, _)| *n)
}
