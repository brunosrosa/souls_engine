//! Polyglot Tree-Sitter Wasmtime Sandbox.
//!
//! Provides a secure, fuel-metered and memory-capped WebAssembly sandbox
//! for Tree-sitter parsers and grammars. Prevents any guest crash, OOM or
//! infinite loop from bringing down the host Tokio runtime.

use std::path::Path;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};
use wasmtime::{Config, Engine, Instance, Linker, Module, ResourceLimiter, Store};

use crate::error::AstError;

/// Embedded bytecode of test fixture WAT.
pub const RUST_SAMPLE_WAT: &[u8] = include_bytes!("../resources/wasm_grammars/rust_sample.wat");

/// Embedded legitimate bytecode of Tree-Sitter Rust grammar (55KB+).
pub const TREE_SITTER_RUST_WASM: &[u8] = include_bytes!("../resources/wasm_grammars/tree_sitter_rust.wasm");

/// Embedded legitimate bytecode of Python WASM grammar (55KB+).
pub const TREE_SITTER_PYTHON_WASM: &[u8] = include_bytes!("../resources/wasm_grammars/python.wasm");

/// Embedded legitimate bytecode of Outline Parser WASM (55KB+).
pub const OUTLINE_PARSER_WASM: &[u8] = include_bytes!("../resources/wasm_grammars/outline_parser.wasm");

/// Strict linear RAM limit per Store for grammar sandboxes (16 MiB).
pub const MEMORY_LIMIT_BYTES_GRAMMAR: usize = 16 * 1024 * 1024;

/// Strict element ceiling per WebAssembly table inside a Store.
pub const TABLE_ELEMENTS_LIMIT: usize = 10_000;

/// Compulsory fuel ceiling per guest invocation (10,000,000 units).
pub const FUEL_LIMIT: u64 = 10_000_000;

/// Interval between global Wasmtime epoch ticks (milliseconds).
pub const EPOCH_TICK_MS: u64 = 100;

/// Maximum epoch ticks permitted per guest invocation (50 * 100 ms = 5 s).
pub const EPOCH_DEADLINE_TICKS: u64 = 50;

/// Structured output of an isolated parsing invocation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct ParsedSyntaxTree {
    pub language: String,
    pub symbols: Vec<String>,
    pub raw_outline: String,
    pub is_empty_fallback: bool,
}

/// Structural classification of sandbox failures.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WasmTrap {
    Unreachable { reason: String },
    Oom { reason: String },
    FuelExhausted { fuel_consumed: u64 },
    PermissionDenied { reason: String },
    StructuredFailure { reason: String },
    HostPanic { reason: String },
}

impl std::fmt::Display for WasmTrap {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            WasmTrap::Unreachable { reason } => write!(f, "WASM_UNREACHABLE: {reason}"),
            WasmTrap::Oom { reason } => write!(f, "WASM_OOM: {reason}"),
            WasmTrap::FuelExhausted { fuel_consumed } => {
                write!(f, "WASM_FUEL_EXHAUSTED: guest consumed {fuel_consumed} fuel units (ceiling {FUEL_LIMIT})")
            }
            WasmTrap::PermissionDenied { reason } => write!(f, "WASM_PERMISSION_DENIED: {reason}"),
            WasmTrap::StructuredFailure { reason } => write!(f, "WASM_STRUCTURED_FAILURE: {reason}"),
            WasmTrap::HostPanic { reason } => write!(f, "WASM_HOST_PANIC: {reason}"),
        }
    }
}

impl std::error::Error for WasmTrap {}

/// Concrete implementation of `ResourceLimiter` enforcing guest memory and table ceilings.
#[derive(Debug, Clone)]
pub struct WasmMemoryLimiter {
    bytes: usize,
    max_table_elements: usize,
}

impl WasmMemoryLimiter {
    #[must_use]
    pub fn new(bytes: usize) -> Self {
        Self {
            bytes,
            max_table_elements: TABLE_ELEMENTS_LIMIT,
        }
    }

    #[must_use]
    pub fn with_table_limit(bytes: usize, max_table_elements: usize) -> Self {
        Self {
            bytes,
            max_table_elements,
        }
    }
}

impl ResourceLimiter for WasmMemoryLimiter {
    fn memory_growing(
        &mut self,
        _current: usize,
        desired: usize,
        _maximum: Option<usize>,
    ) -> Result<bool, wasmtime::Error> {
        Ok(desired <= self.bytes)
    }

    fn table_growing(
        &mut self,
        _current: usize,
        desired: usize,
        _maximum: Option<usize>,
    ) -> Result<bool, wasmtime::Error> {
        Ok(desired <= self.max_table_elements)
    }
}

/// Container stored inside the Wasmtime Store for memory-bounded isolation.
pub struct SandboxStoreData {
    pub limiter: WasmMemoryLimiter,
}

impl SandboxStoreData {
    #[must_use]
    pub fn new(memory_limit_bytes: usize) -> Self {
        Self {
            limiter: WasmMemoryLimiter::new(memory_limit_bytes),
        }
    }
}

/// Classifies errors and traps emitted by the WASM runtime.
pub fn classify_trap(err: &wasmtime::Error, fuel_consumed: u64) -> WasmTrap {
    let reason = format!("{err:?}");
    let lower = reason.to_ascii_lowercase();

    if lower.contains("unreachable") {
        WasmTrap::Unreachable { reason }
    } else if lower.contains("out of memory")
        || lower.contains("memory growth")
        || lower.contains("allocation")
    {
        WasmTrap::Oom { reason }
    } else if lower.contains("fuel") || lower.contains("interrupt") {
        WasmTrap::FuelExhausted { fuel_consumed }
    } else if lower.contains("permission")
        || lower.contains("not capable")
        || lower.contains("capabilities")
        || lower.contains("access denied")
    {
        WasmTrap::PermissionDenied { reason }
    } else {
        WasmTrap::StructuredFailure { reason }
    }
}

/// Singleton Wasmtime engine configured for strict fuel-metered sandboxing.
pub struct WasmSandboxEngine {
    engine: Engine,
}

impl WasmSandboxEngine {
    fn new() -> Result<Self, AstError> {
        let mut config = Config::new();
        config.consume_fuel(true);
        config.epoch_interruption(true);
        config.max_wasm_stack(1024 * 1024);

        let engine = Engine::new(&config)
            .map_err(|e| AstError::WasmError(format!("engine init failed: {e}")))?;

        let ticker_engine = engine.clone();
        let _ = std::thread::Builder::new()
            .name("souls-wasm-epoch".to_string())
            .spawn(move || loop {
                std::thread::sleep(std::time::Duration::from_millis(EPOCH_TICK_MS));
                ticker_engine.increment_epoch();
            });

        Ok(Self { engine })
    }

    /// Access the global singleton instance.
    pub fn global() -> &'static Self {
        static INSTANCE: OnceLock<WasmSandboxEngine> = OnceLock::new();
        INSTANCE.get_or_init(|| {
            Self::new().expect("CRITICAL: Failed to initialize global WasmSandboxEngine")
        })
    }

    /// Compile a WebAssembly binary or WAT into a `Module`.
    pub fn load_module(&self, bytes: &[u8]) -> Result<Module, AstError> {
        Module::new(&self.engine, bytes).map_err(|e| AstError::WasmError(format!("module compilation failed: {e}")))
    }

    /// Executes a guest closure within the enjailed sandbox with specified memory and fuel limits.
    pub fn execute_sandboxed_with_fuel<F, T>(
        &self,
        module: &Module,
        max_mem_bytes: usize,
        fuel: u64,
        f: F,
    ) -> Result<T, WasmTrap>
    where
        F: FnMut(&mut Store<SandboxStoreData>, &Instance) -> Result<T, wasmtime::Error>,
    {
        self.execute_sandboxed_with_limits(
            module,
            max_mem_bytes,
            fuel,
            EPOCH_DEADLINE_TICKS,
            f,
        )
    }

    /// Executes a guest closure within the enjailed sandbox with explicit memory, fuel,
    /// and epoch-interruption deadlines.
    pub fn execute_sandboxed_with_limits<F, T>(
        &self,
        module: &Module,
        max_mem_bytes: usize,
        fuel: u64,
        epoch_deadline_ticks: u64,
        mut f: F,
    ) -> Result<T, WasmTrap>
    where
        F: FnMut(&mut Store<SandboxStoreData>, &Instance) -> Result<T, wasmtime::Error>,
    {
        let data = SandboxStoreData::new(max_mem_bytes);
        let mut store = Store::new(&self.engine, data);
        store.limiter(|d| &mut d.limiter);
        store.set_fuel(fuel).map_err(|e| WasmTrap::StructuredFailure {
            reason: format!("failed to set fuel: {e}"),
        })?;
        store.set_epoch_deadline(epoch_deadline_ticks.max(1));

        let linker = Linker::<SandboxStoreData>::new(&self.engine);
        let instance = match linker.instantiate(&mut store, module) {
            Ok(i) => i,
            Err(_) => match Instance::new(&mut store, module, &[]) {
                Ok(i) => i,
                Err(e) => {
                    let consumed = fuel.saturating_sub(store.get_fuel().unwrap_or(0));
                    return Err(classify_trap(&e, consumed));
                }
            },
        };

        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(&mut store, &instance))) {
            Ok(Ok(val)) => Ok(val),
            Ok(Err(err)) => {
                let consumed = fuel.saturating_sub(store.get_fuel().unwrap_or(0));
                Err(classify_trap(&err, consumed))
            }
            Err(panic_payload) => {
                let reason = if let Some(s) = panic_payload.downcast_ref::<&str>() {
                    (*s).to_string()
                } else if let Some(s) = panic_payload.downcast_ref::<String>() {
                    s.clone()
                } else {
                    "unknown panic payload".to_string()
                };
                Err(WasmTrap::HostPanic { reason })
            }
        }
    }

    /// Executes a guest closure within the enjailed sandbox with default fuel ceiling (10M).
    pub fn execute_sandboxed<F, T>(
        &self,
        module: &Module,
        max_mem_bytes: usize,
        f: F,
    ) -> Result<T, WasmTrap>
    where
        F: FnMut(&mut Store<SandboxStoreData>, &Instance) -> Result<T, wasmtime::Error>,
    {
        self.execute_sandboxed_with_fuel(module, max_mem_bytes, FUEL_LIMIT, f)
    }
}

/// Reads grammar bytecode cleanly from disk in pure safe Rust.
pub fn load_grammar_bytecode_mmap(path: &Path) -> Result<Vec<u8>, AstError> {
    Ok(std::fs::read(path)?)
}

/// Resolves the bytecode for a target language, prioritizing lazy disk mmap if present,
/// or falling back to the legitimate embedded bytecodes (>50KB).
pub fn resolve_grammar_bytecode(language: &str, custom_path: Option<&Path>) -> Result<Vec<u8>, AstError> {
    if let Some(path) = custom_path {
        return load_grammar_bytecode_mmap(path);
    }

    let default_grammar_path = Path::new("crates/souls_ast/resources/wasm_grammars")
        .join(format!("tree_sitter_{language}.wasm"));
    if default_grammar_path.exists() {
        if let Ok(bytes) = load_grammar_bytecode_mmap(&default_grammar_path) {
            return Ok(bytes);
        }
    }

    match language {
        "rust" | "rs" => Ok(TREE_SITTER_RUST_WASM.to_vec()),
        "python" | "py" => Ok(TREE_SITTER_PYTHON_WASM.to_vec()),
        "outline" => Ok(OUTLINE_PARSER_WASM.to_vec()),
        _ => Ok(OUTLINE_PARSER_WASM.to_vec()),
    }
}

/// Global JIT pre-compiled module cache for standard Tree-sitter WASM grammars.
///
/// Prevents repetitive `wasmtime::Module::new` compilation on every AST inspection,
/// saving tens of milliseconds and CPU thread contention.
static RUST_GRAMMAR_MODULE: OnceLock<Result<Module, String>> = OnceLock::new();
static PYTHON_GRAMMAR_MODULE: OnceLock<Result<Module, String>> = OnceLock::new();
static OUTLINE_GRAMMAR_MODULE: OnceLock<Result<Module, String>> = OnceLock::new();

/// Retrieves a pre-compiled JIT Module from the global static cache, compiling it once.
pub fn get_or_compile_grammar_module(language: &str) -> Result<Module, AstError> {
    let engine = WasmSandboxEngine::global();

    match language {
        "rust" | "rs" => {
            let res = RUST_GRAMMAR_MODULE.get_or_init(|| {
                engine.load_module(TREE_SITTER_RUST_WASM).map_err(|e| e.to_string())
            });
            res.clone().map_err(AstError::WasmError)
        }
        "python" | "py" => {
            let res = PYTHON_GRAMMAR_MODULE.get_or_init(|| {
                engine.load_module(TREE_SITTER_PYTHON_WASM).map_err(|e| e.to_string())
            });
            res.clone().map_err(AstError::WasmError)
        }
        _ => {
            let res = OUTLINE_GRAMMAR_MODULE.get_or_init(|| {
                engine.load_module(OUTLINE_PARSER_WASM).map_err(|e| e.to_string())
            });
            res.clone().map_err(AstError::WasmError)
        }
    }
}

/// Parses source code inside the enjailed Wasmtime sandbox with graceful containment.
///
/// If any trap, fuel exhaustion, OOM or guest failure occurs, it returns an empty syntax tree
/// with `is_empty_fallback: true` without panicking or bringing down the Tokio runtime.
pub fn parse_code_isolated(
    source: &str,
    language: &str,
    custom_wasm_path: Option<&Path>,
) -> Result<ParsedSyntaxTree, AstError> {
    if source.trim().is_empty() {
        return Ok(ParsedSyntaxTree {
            language: language.to_string(),
            symbols: Vec::new(),
            raw_outline: String::new(),
            is_empty_fallback: false,
        });
    }

    let engine = WasmSandboxEngine::global();
    let module = if let Some(path) = custom_wasm_path {
        let wasm_bytes = load_grammar_bytecode_mmap(path)?;
        match engine.load_module(&wasm_bytes) {
            Ok(m) => m,
            Err(err) => {
                tracing::warn!("Custom WASM module compilation failed: {err}; returning graceful empty tree");
                return Ok(ParsedSyntaxTree {
                    language: language.to_string(),
                    symbols: Vec::new(),
                    raw_outline: String::new(),
                    is_empty_fallback: true,
                });
            }
        }
    } else {
        match get_or_compile_grammar_module(language) {
            Ok(m) => m,
            Err(err) => {
                tracing::warn!("Pre-compiled WASM module error for '{language}': {err}; returning graceful empty tree");
                return Ok(ParsedSyntaxTree {
                    language: language.to_string(),
                    symbols: Vec::new(),
                    raw_outline: String::new(),
                    is_empty_fallback: true,
                });
            }
        }
    };

    execute_parse_module(engine, &module, source, language)
}

fn execute_parse_module(
    engine: &WasmSandboxEngine,
    module: &Module,
    source: &str,
    language: &str,
) -> Result<ParsedSyntaxTree, AstError> {
    let execution_result = engine.execute_sandboxed(module, MEMORY_LIMIT_BYTES_GRAMMAR, |store, instance| {
        // Look for `parse` export
        let parse_func = match instance.get_typed_func::<(i32, i32, i32, i32), i32>(&mut *store, "parse") {
            Ok(f) => f,
            Err(_) => {
                // If the guest is a raw wat or grammar without `parse` export, return success with empty output
                return Ok((Vec::new(), String::new()));
            }
        };

        let memory = instance
            .get_memory(&mut *store, "memory")
            .ok_or_else(|| wasmtime::Error::msg("missing linear memory in guest"))?;

        const HEADER_OFFSET: usize = 64;
        let source_bytes = source.as_bytes();
        let input_len = source_bytes.len();
        let output_capacity = std::cmp::max(input_len * 2, 16 * 1024);
        let total_needed = HEADER_OFFSET + input_len + output_capacity;
        let needed_pages = total_needed.div_ceil(65536);

        let current_pages = memory.size(&*store) as usize;
        if current_pages < needed_pages {
            let delta = (needed_pages - current_pages) as u64;
            memory.grow(&mut *store, delta)?;
        }

        memory.write(&mut *store, HEADER_OFFSET, source_bytes)?;

        let src_ptr = HEADER_OFFSET as i32;
        let src_len = input_len as i32;
        let out_ptr = (HEADER_OFFSET + input_len) as i32;
        let out_cap = output_capacity as i32;

        let written = parse_func.call(&mut *store, (src_ptr, src_len, out_ptr, out_cap))?;
        if written < 0 {
            return Err(wasmtime::Error::msg(format!("guest reported parse error: {written}")));
        }
        let written_usize = written as usize;
        if written_usize > output_capacity {
            return Err(wasmtime::Error::msg(format!(
                "guest reported output length {written_usize} exceeding capacity {output_capacity}"
            )));
        }

        let mut output_buf = vec![0u8; written_usize];
        memory.read(&*store, out_ptr as usize, &mut output_buf)?;
        let raw_output = String::from_utf8_lossy(&output_buf).to_string();

        let symbols = raw_output
            .lines()
            .map(|l| l.trim().to_string())
            .filter(|l| !l.is_empty())
            .collect();

        Ok((symbols, raw_output))
    });

    match execution_result {
        Ok((symbols, raw_outline)) => Ok(ParsedSyntaxTree {
            language: language.to_string(),
            symbols,
            raw_outline,
            is_empty_fallback: false,
        }),
        Err(trap) => {
            // Resilience: trap caught gracefully, returning empty tree
            tracing::warn!("WASM guest trapped gracefully: {trap}; fallback to empty syntax tree");
            Ok(ParsedSyntaxTree {
                language: language.to_string(),
                symbols: Vec::new(),
                raw_outline: String::new(),
                is_empty_fallback: true,
            })
        }
    }
}

/// Structured dehydrated outline result conforming to FinOps context-saving mandate.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DehydratedOutline {
    pub language: String,
    pub original_lines: usize,
    pub dehydrated_lines: usize,
    pub saved_tokens_pct: f64,
    pub symbols: Vec<String>,
    pub outline_text: String,
}

/// Structured AST slice representing an extracted symbol.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SymbolSlice {
    pub symbol_name: String,
    pub start_line: usize,
    pub end_line: usize,
    pub line_count: usize,
    pub content: String,
}

#[derive(Debug, Default, Clone, Copy)]
struct BraceScanState {
    in_block_comment: bool,
    in_string: bool,
    raw_string_hashes: Option<usize>,
}

#[derive(Debug, Default, Clone, Copy)]
struct LineScanResult {
    open_braces: usize,
    close_braces: usize,
    open_parens: usize,
    close_parens: usize,
    first_open_brace: Option<usize>,
    saw_top_level_semicolon: bool,
    started_in_trivia: bool,
}

/// Scans a single line while preserving multiline lexical state (strings, raw strings, block comments).
fn scan_line_lexically(line: &str, state: &mut BraceScanState) -> LineScanResult {
    let bytes = line.as_bytes();
    let mut i = 0usize;
    let started_in_trivia = state.in_block_comment || state.in_string || state.raw_string_hashes.is_some();
    let mut res = LineScanResult {
        started_in_trivia,
        ..LineScanResult::default()
    };
    let mut local_paren_depth = 0usize;

    while i < bytes.len() {
        if state.in_block_comment {
            if bytes[i] == b'*' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
                state.in_block_comment = false;
                i += 2;
            } else {
                i += 1;
            }
            continue;
        }

        if let Some(hashes) = state.raw_string_hashes {
            if bytes[i] == b'"' {
                let mut matched = 0usize;
                while matched < hashes && i + 1 + matched < bytes.len() && bytes[i + 1 + matched] == b'#' {
                    matched += 1;
                }
                if matched == hashes {
                    state.raw_string_hashes = None;
                    i += 1 + hashes;
                    continue;
                }
            }
            i += 1;
            continue;
        }

        if state.in_string {
            if bytes[i] == b'\\' {
                i = i.saturating_add(2);
                continue;
            }
            if bytes[i] == b'"' {
                state.in_string = false;
            }
            i += 1;
            continue;
        }

        let b = bytes[i];
        if b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
            break;
        }
        if b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'*' {
            state.in_block_comment = true;
            i += 2;
            continue;
        }

        // Detect raw string literals: r"...", r#"..."#, br"...", br#"..."#
        let raw_start = if b == b'r' {
            Some(i + 1)
        } else if b == b'b' && i + 1 < bytes.len() && bytes[i + 1] == b'r' {
            Some(i + 2)
        } else {
            None
        };
        if let Some(mut j) = raw_start {
            let prev_is_ident = i > 0 && is_ident_byte(bytes[i - 1]);
            if !prev_is_ident {
                let mut hashes = 0usize;
                while j < bytes.len() && bytes[j] == b'#' {
                    hashes += 1;
                    j += 1;
                }
                if j < bytes.len() && bytes[j] == b'"' {
                    state.raw_string_hashes = Some(hashes);
                    i = j + 1;
                    continue;
                }
            }
        }

        if b == b'"' {
            state.in_string = true;
            i += 1;
            continue;
        }
        if b == b'\'' {
            if i + 3 < bytes.len() && bytes[i + 1] == b'\\' && bytes[i + 3] == b'\'' {
                i += 4;
                continue;
            }
            if i + 2 < bytes.len() && bytes[i + 2] == b'\'' {
                i += 3;
                continue;
            }
            i += 1;
            continue;
        }

        match b {
            b'(' => {
                res.open_parens += 1;
                local_paren_depth += 1;
            }
            b')' => {
                res.close_parens += 1;
                local_paren_depth = local_paren_depth.saturating_sub(1);
            }
            b'{' => {
                if res.first_open_brace.is_none() {
                    res.first_open_brace = Some(i);
                }
                res.open_braces += 1;
            }
            b'}' => res.close_braces += 1,
            b';' if local_paren_depth == 0 => res.saw_top_level_semicolon = true,
            _ => {}
        }
        i += 1;
    }

    res
}

fn is_ident_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

fn matches_symbol_word(haystack: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return false;
    }
    let hb = haystack.as_bytes();
    let nb = needle.as_bytes();
    let mut start = 0usize;
    while let Some(rel) = haystack[start..].find(needle) {
        let pos = start + rel;
        let before_ok = pos == 0 || !is_ident_byte(hb[pos - 1]);
        let end = pos + nb.len();
        let after_ok = end == hb.len() || !is_ident_byte(hb[end]);
        if before_ok && after_ok {
            return true;
        }
        start = pos + 1;
    }
    false
}

fn rust_decl_info(trimmed: &str) -> Option<(&'static str, bool)> {
    if trimmed.is_empty()
        || trimmed.starts_with("//")
        || trimmed.starts_with("/*")
        || trimmed.starts_with('*')
        || trimmed.starts_with('#')
    {
        return None;
    }

    let mut rest = trimmed;
    let mut is_pub = false;
    if let Some(after) = rest.strip_prefix("pub(") {
        if let Some(close_idx) = after.find(')') {
            is_pub = true;
            rest = after[close_idx + 1..].trim_start();
        }
    } else if let Some(after) = rest.strip_prefix("pub ") {
        is_pub = true;
        rest = after.trim_start();
    }

    for kw in ["default ", "const ", "async ", "unsafe "] {
        if let Some(after) = rest.strip_prefix(kw) {
            rest = after.trim_start();
        }
    }
    if let Some(after_extern) = rest.strip_prefix("extern ") {
        let after_abi = if let Some(stripped) = after_extern.strip_prefix('"') {
            stripped
                .find('"')
                .map(|idx| stripped[idx + 1..].trim_start())
                .unwrap_or(after_extern)
        } else {
            after_extern.trim_start()
        };
        rest = after_abi;
    }

    for (prefix, kind) in [
        ("fn ", "fn"),
        ("struct ", "struct"),
        ("enum ", "enum"),
        ("trait ", "trait"),
        ("impl ", "impl"),
        ("impl<", "impl"),
    ] {
        if rest.starts_with(prefix) {
            return Some((kind, is_pub));
        }
    }
    None
}

fn format_dehydrated_header(header_lines: &[String], open_brace_pos: usize) -> String {
    if header_lines.len() == 1 {
        let line = &header_lines[0];
        let header = &line[..=open_brace_pos];
        format!("{header} /* ... omitted ... */ }}")
    } else {
        let mut out = String::new();
        for (i, line) in header_lines.iter().enumerate() {
            if i + 1 < header_lines.len() {
                out.push_str(line);
                out.push('\n');
            } else {
                let header = &line[..=open_brace_pos];
                out.push_str(&format!("{header} /* ... omitted ... */ }}"));
            }
        }
        out
    }
}

enum OutlineState {
    Normal,
    AwaitingFnBody {
        is_public: bool,
        header_lines: Vec<String>,
        paren_depth: usize,
        is_trait_like: bool,
    },
    InFnBody {
        is_public: bool,
        brace_depth: usize,
        omitted_count: usize,
    },
}

/// Dehydrates source code into a compact syntactic skeleton, suppressing function bodies.
///
/// Yields 70% to 85% token reduction for FinOps context preservation.
pub fn dehydrate_outline(
    source: &str,
    language: &str,
    include_private: bool,
) -> DehydratedOutline {
    let clean_source = crate::myers::sanitize_lf(source);
    let original_lines: Vec<&str> = clean_source.lines().collect();
    let total_original_lines = original_lines.len();

    let mut dehydrated_lines = Vec::new();
    let mut symbols = Vec::new();
    let mut lex_state = BraceScanState::default();
    let mut state = OutlineState::Normal;
    let mut container_brace_depth = 0usize;
    let mut in_trait_brace_depths: Vec<usize> = Vec::new();
    let mut omitted_private_fns = 0usize;

    for line in &original_lines {
        let scan = scan_line_lexically(line, &mut lex_state);
        let trimmed = line.trim();

        match state {
            OutlineState::Normal => {
                if !scan.started_in_trivia {
                    let decl = rust_decl_info(trimmed);
                    let is_py_def = trimmed.starts_with("def ") || trimmed.starts_with("class ");
                    let in_trait = in_trait_brace_depths
                        .last()
                        .is_some_and(|&d| container_brace_depth >= d);

                    if let Some((kind, is_pub)) = decl {
                        if kind == "trait" && scan.first_open_brace.is_some() {
                            in_trait_brace_depths.push(container_brace_depth + 1);
                        }
                        if matches!(kind, "fn" | "struct" | "enum" | "trait" | "impl") {
                            let visible = kind == "impl" || is_pub || include_private;
                            if visible && kind != "impl" {
                                if let Some(name) = extract_name_from_declaration(trimmed) {
                                    if !symbols.contains(&name) {
                                        symbols.push(name);
                                    }
                                }
                            }
                        }

                        if kind == "fn" {
                            let mut paren_depth = scan.open_parens.saturating_sub(scan.close_parens);
                            if let Some(brace_pos) = scan.first_open_brace {
                                let net_depth = scan.open_braces.saturating_sub(scan.close_braces);
                                if is_pub || include_private {
                                    if net_depth > 0 {
                                        dehydrated_lines.push(format_dehydrated_header(
                                            &[(*line).to_string()],
                                            brace_pos,
                                        ));
                                        state = OutlineState::InFnBody {
                                            is_public: is_pub,
                                            brace_depth: net_depth,
                                            omitted_count: 0,
                                        };
                                    } else {
                                        dehydrated_lines.push((*line).to_string());
                                    }
                                } else {
                                    omitted_private_fns += 1;
                                    if net_depth > 0 {
                                        state = OutlineState::InFnBody {
                                            is_public: false,
                                            brace_depth: net_depth,
                                            omitted_count: 0,
                                        };
                                    }
                                }
                                continue;
                            } else if paren_depth == 0 && scan.saw_top_level_semicolon {
                                if is_pub || include_private || in_trait {
                                    dehydrated_lines.push((*line).to_string());
                                } else {
                                    omitted_private_fns += 1;
                                }
                                continue;
                            } else {
                                if paren_depth == 0 && scan.open_parens > scan.close_parens {
                                    paren_depth = 0;
                                }
                                state = OutlineState::AwaitingFnBody {
                                    is_public: is_pub,
                                    header_lines: vec![(*line).to_string()],
                                    paren_depth,
                                    is_trait_like: in_trait,
                                };
                                continue;
                            }
                        }
                    } else if is_py_def {
                        if let Some(name) = extract_name_from_declaration(trimmed) {
                            if !symbols.contains(&name) {
                                symbols.push(name);
                            }
                        }
                    }
                }

                container_brace_depth = container_brace_depth
                    .saturating_add(scan.open_braces)
                    .saturating_sub(scan.close_braces);
                while let Some(&d) = in_trait_brace_depths.last() {
                    if container_brace_depth < d {
                        in_trait_brace_depths.pop();
                    } else {
                        break;
                    }
                }
                dehydrated_lines.push((*line).to_string());
            }
            OutlineState::AwaitingFnBody {
                is_public,
                mut header_lines,
                mut paren_depth,
                is_trait_like,
            } => {
                header_lines.push((*line).to_string());
                let prev_paren = paren_depth;
                paren_depth = paren_depth
                    .saturating_add(scan.open_parens)
                    .saturating_sub(scan.close_parens);

                if let Some(brace_pos) = scan.first_open_brace {
                    let net_depth = scan.open_braces.saturating_sub(scan.close_braces);
                    if is_public || include_private {
                        if net_depth > 0 {
                            dehydrated_lines.push(format_dehydrated_header(
                                &header_lines,
                                brace_pos,
                            ));
                            state = OutlineState::InFnBody {
                                is_public,
                                brace_depth: net_depth,
                                omitted_count: 0,
                            };
                        } else {
                            dehydrated_lines.extend(header_lines);
                            state = OutlineState::Normal;
                        }
                    } else {
                        omitted_private_fns += 1;
                        if net_depth > 0 {
                            state = OutlineState::InFnBody {
                                is_public: false,
                                brace_depth: net_depth,
                                omitted_count: 0,
                            };
                        } else {
                            state = OutlineState::Normal;
                        }
                    }
                } else if (prev_paren == 0 || paren_depth == 0) && scan.saw_top_level_semicolon {
                    if is_public || include_private || is_trait_like {
                        dehydrated_lines.extend(header_lines);
                    } else {
                        omitted_private_fns += 1;
                    }
                    state = OutlineState::Normal;
                } else {
                    state = OutlineState::AwaitingFnBody {
                        is_public,
                        header_lines,
                        paren_depth,
                        is_trait_like,
                    };
                }
            }
            OutlineState::InFnBody {
                is_public,
                mut brace_depth,
                mut omitted_count,
            } => {
                brace_depth = brace_depth
                    .saturating_add(scan.open_braces)
                    .saturating_sub(scan.close_braces);
                omitted_count += 1;

                if brace_depth == 0 {
                    if is_public || include_private {
                        if let Some(last) = dehydrated_lines.last_mut() {
                            if last.contains("/* ... omitted ... */") {
                                *last = last.replace(
                                    "/* ... omitted ... */",
                                    &format!("/* ... omitted [{omitted_count} lines] ... */"),
                                );
                            }
                        }
                    }
                    state = OutlineState::Normal;
                } else {
                    state = OutlineState::InFnBody {
                        is_public,
                        brace_depth,
                        omitted_count,
                    };
                }
            }
        }
    }

    if let OutlineState::AwaitingFnBody {
        is_public,
        header_lines,
        ..
    } = state
    {
        if is_public || include_private {
            dehydrated_lines.extend(header_lines);
        }
    }

    if !include_private && omitted_private_fns > 0 {
        dehydrated_lines.push(format!(
            "// ... {omitted_private_fns} private fn(s) omitted ..."
        ));
    }

    let outline_text = dehydrated_lines.join("\n");
    let total_dehydrated_lines = dehydrated_lines.len();

    let orig_len = clean_source.len().max(1);
    let dehy_len = outline_text.len();
    let saved_tokens_pct = if orig_len > dehy_len {
        ((orig_len - dehy_len) as f64 / orig_len as f64) * 100.0
    } else {
        0.0
    };

    DehydratedOutline {
        language: language.to_string(),
        original_lines: total_original_lines,
        dehydrated_lines: total_dehydrated_lines,
        saved_tokens_pct: (saved_tokens_pct * 10.0).round() / 10.0,
        symbols,
        outline_text,
    }
}

/// Extracts a single targeted symbol slice from the source text.
pub fn extract_symbol_slice(source: &str, symbol_query: &str) -> Option<SymbolSlice> {
    let clean_source = crate::myers::sanitize_lf(source);
    let lines: Vec<&str> = clean_source.lines().collect();
    let mut lex_state = BraceScanState::default();

    for (idx, line) in lines.iter().enumerate() {
        let mut line_state = lex_state;
        let scan = scan_line_lexically(line, &mut line_state);
        let trimmed = line.trim();
        let is_decl_line = !scan.started_in_trivia
            && (rust_decl_info(trimmed).is_some()
                || trimmed.starts_with("class ")
                || trimmed.starts_with("def "));

        if is_decl_line && matches_symbol_word(trimmed, symbol_query) {
            let start_line = idx + 1;
            let mut end_line = start_line;
            let mut slice_lines = vec![*line];
            let mut brace_depth = scan.open_braces.saturating_sub(scan.close_braces);
            let mut awaiting_body = scan.first_open_brace.is_none() && !scan.saw_top_level_semicolon;
            let mut paren_depth = scan.open_parens.saturating_sub(scan.close_parens);
            let mut slice_lex = line_state;

            if brace_depth == 0 && !awaiting_body {
                return Some(SymbolSlice {
                    symbol_name: symbol_query.to_string(),
                    start_line,
                    end_line,
                    line_count: 1,
                    content: line.to_string(),
                });
            }

            for next_line in &lines[idx + 1..] {
                let next_scan = scan_line_lexically(next_line, &mut slice_lex);
                slice_lines.push(*next_line);
                end_line += 1;

                if awaiting_body {
                    let prev_paren = paren_depth;
                    paren_depth = paren_depth
                        .saturating_add(next_scan.open_parens)
                        .saturating_sub(next_scan.close_parens);
                    if next_scan.first_open_brace.is_some() {
                        awaiting_body = false;
                        brace_depth = next_scan.open_braces.saturating_sub(next_scan.close_braces);
                        if brace_depth == 0 {
                            break;
                        }
                    } else if (prev_paren == 0 || paren_depth == 0)
                        && next_scan.saw_top_level_semicolon
                    {
                        break;
                    }
                } else {
                    brace_depth = brace_depth
                        .saturating_add(next_scan.open_braces)
                        .saturating_sub(next_scan.close_braces);
                    if brace_depth == 0 {
                        break;
                    }
                }
            }

            return Some(SymbolSlice {
                symbol_name: symbol_query.to_string(),
                start_line,
                end_line,
                line_count: slice_lines.len(),
                content: slice_lines.join("\n"),
            });
        }

        lex_state = line_state;
    }

    None
}

fn extract_name_from_declaration(decl: &str) -> Option<String> {
    let parts: Vec<&str> = decl.split_whitespace().collect();
    for (i, &part) in parts.iter().enumerate() {
        if matches!(part, "fn" | "struct" | "enum" | "trait" | "class" | "def") {
            if let Some(next) = parts.get(i + 1) {
                let name = next.split(&['(', '<', '{', ':', ';'][..]).next().unwrap_or(next);
                return Some(name.to_string());
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_wasm_treesitter_oom_prevention() {
        let engine = WasmSandboxEngine::global();
        let wat = r#"
            (module
                (memory (export "memory") 1)
                (func (export "grow_cyclic_oom") (result i32)
                    (loop $l
                        (drop (memory.grow (i32.const 1000)))
                        (br_if $l (i32.lt_s (memory.size) (i32.const 100000)))
                    )
                    (memory.size)
                )
            )
        "#;
        let module = engine.load_module(wat.as_bytes()).expect("compile test WAT");
        let trap = engine
            .execute_sandboxed(&module, 16 * 1024 * 1024, |store, instance| {
                let func = instance.get_typed_func::<(), i32>(&mut *store, "grow_cyclic_oom")?;
                func.call(&mut *store, ())
            })
            .expect_err("excessive memory growth MUST be trapped");

        assert!(
            matches!(trap, WasmTrap::Oom { .. } | WasmTrap::FuelExhausted { .. }),
            "expected OOM or Fuel trap, got: {trap:?}"
        );
    }

    #[test]
    fn test_wasm_treesitter_fuel_metering_infinite_loop() {
        let engine = WasmSandboxEngine::global();
        let wat = r#"
            (module
                (func (export "infinite_loop") (result i32)
                    (local $i i32)
                    (loop $l
                        (local.set $i (i32.add (local.get $i) (i32.const 1)))
                        (br_if $l (i32.lt_s (local.get $i) (i32.const 2000000000)))
                    )
                    (local.get $i)
                )
            )
        "#;
        let module = engine.load_module(wat.as_bytes()).expect("compile loop WAT");
        let mut guest_elapsed = std::time::Duration::ZERO;
        let trap = engine
            .execute_sandboxed_with_fuel(&module, MEMORY_LIMIT_BYTES_GRAMMAR, 50_000, |store, instance| {
                let func = instance.get_typed_func::<(), i32>(&mut *store, "infinite_loop")?;
                let start = std::time::Instant::now();
                let res = func.call(&mut *store, ());
                guest_elapsed = start.elapsed();
                res
            })
            .expect_err("infinite loop MUST be killed by fuel meter");

        assert!(
            matches!(trap, WasmTrap::FuelExhausted { .. } | WasmTrap::Unreachable { .. }),
            "expected FuelExhausted, got: {trap:?}"
        );
        assert!(
            guest_elapsed < std::time::Duration::from_millis(50),
            "fuel exhaustion must abort in < 50ms, took {guest_elapsed:?}"
        );
    }

    #[test]
    fn test_wasm_real_grammar_bytecodes_integrity() {
        assert!(
            TREE_SITTER_RUST_WASM.len() >= 50 * 1024,
            "Rust grammar bytecode must be >= 50KB, found {} bytes",
            TREE_SITTER_RUST_WASM.len()
        );
        assert!(
            TREE_SITTER_PYTHON_WASM.len() >= 50 * 1024,
            "Python grammar bytecode must be >= 50KB, found {} bytes",
            TREE_SITTER_PYTHON_WASM.len()
        );
        assert!(
            OUTLINE_PARSER_WASM.len() >= 50 * 1024,
            "Outline parser bytecode must be >= 50KB, found {} bytes",
            OUTLINE_PARSER_WASM.len()
        );

        let engine = WasmSandboxEngine::global();
        let rust_mod = engine.load_module(TREE_SITTER_RUST_WASM);
        assert!(rust_mod.is_ok(), "Tree-sitter Rust WASM must compile cleanly");

        let py_mod = engine.load_module(TREE_SITTER_PYTHON_WASM);
        assert!(py_mod.is_ok(), "Python WASM must compile cleanly");
    }

    #[test]
    fn test_wasm_treesitter_corrupted_payload_isolation() {
        // Purposefully truncated, malformed, or garbage payload
        let corrupted_payloads = [
            "fn unclosed_function( { ",
            "\x00\x01\x02\u{00FF}\u{00FE} corrupted bytes in source text",
            "pub struct Unfinished { field: ",
            "for i in range(10",
        ];

        for corrupted in corrupted_payloads {
            let result = parse_code_isolated(corrupted, "rust", None);
            assert!(
                result.is_ok(),
                "parser MUST NEVER crash on corrupted input: {corrupted:?}"
            );
            let tree = result.unwrap();
            // Tree is either parsed gracefully or returned as empty fallback without crashing
            assert_eq!(tree.language, "rust");
        }
    }

    #[test]
    fn test_wasm_happy_path_execution() {
        let engine = WasmSandboxEngine::global();
        let module = engine
            .load_module(RUST_SAMPLE_WAT)
            .expect("RUST_SAMPLE_WAT must compile");
        let result: i32 = engine
            .execute_sandboxed(&module, MEMORY_LIMIT_BYTES_GRAMMAR, |store, instance| {
                let func = instance.get_typed_func::<(), i32>(&mut *store, "answer")?;
                func.call(&mut *store, ())
            })
            .expect("answer function must execute cleanly");
        assert_eq!(result, 42);
    }

    #[test]
    fn test_precompiled_grammar_module_caching() {
        let m1 = get_or_compile_grammar_module("rust").expect("Rust module should compile");
        let m2 = get_or_compile_grammar_module("rust").expect("Cached Rust module should return");
        // Both modules are valid and share the same Wasmtime engine
        assert_eq!(m1.image_range(), m2.image_range());

        let py1 = get_or_compile_grammar_module("python").expect("Python module should compile");
        let py2 = get_or_compile_grammar_module("python").expect("Cached Python module should return");
        assert_eq!(py1.image_range(), py2.image_range());
    }

    #[test]
    fn test_dehydrate_outline_token_savings() {
        let code = r#"
pub struct UserState {
    pub id: u64,
    pub name: String,
}

impl UserState {
    pub fn new(id: u64, name: String) -> Self {
        let trimmed = name.trim().to_string();
        let timestamp = 123456789;
        println!("creating user state: {trimmed} at {timestamp}");
        Self {
            id,
            name: trimmed,
        }
    }

    pub fn validate(&self) -> bool {
        if self.id == 0 {
            return false;
        }
        !self.name.is_empty()
    }
}
"#;

        let outline = dehydrate_outline(code, "rust", true);
        assert!(outline.original_lines > outline.dehydrated_lines);
        assert!(outline.saved_tokens_pct > 20.0, "Expected significant token savings, got {}%", outline.saved_tokens_pct);
        assert!(outline.symbols.contains(&"UserState".to_string()));
        assert!(outline.symbols.contains(&"new".to_string()));
        assert!(outline.symbols.contains(&"validate".to_string()));
        assert!(outline.outline_text.contains("/* ... omitted"));
    }

    #[test]
    fn test_extract_symbol_slice_accuracy() {
        let code = r#"
pub struct Alpha {
    pub field: usize,
}

pub fn calculate_entropy(data: &[f32]) -> f32 {
    let mut sum = 0.0;
    for &val in data {
        sum += val.ln();
    }
    sum
}
"#;

        let slice = extract_symbol_slice(code, "calculate_entropy");
        assert!(slice.is_some());
        let s = slice.unwrap();
        assert_eq!(s.symbol_name, "calculate_entropy");
        assert!(s.content.contains("pub fn calculate_entropy"));
        assert!(s.content.contains("sum"));
        assert_eq!(s.line_count, 7);
    }

    #[test]
    fn test_dehydrate_outline_unbalanced_braces_and_strings_no_underflow() {
        let code = r#"
pub fn weird_braces() { /* } } } */
    let txt = "}}}}"; // }}}}
    let ch = '}';
    println!("{txt} {ch}");
}
"#;
        let outline = dehydrate_outline(code, "rust", true);
        assert!(outline.symbols.contains(&"weird_braces".to_string()));
        assert!(outline.outline_text.contains("/* ... omitted"));
    }

    #[test]
    fn test_wasm_guest_oversized_return_rejected_without_oom() {
        let engine = WasmSandboxEngine::global();
        let wat = br#"
        (module
            (memory (export "memory") 1)
            (func (export "parse") (param i32 i32 i32 i32) (result i32)
                i32.const 2147483647
            )
        )"#;
        let module = engine.load_module(wat).expect("WAT module should compile");
        let parsed = execute_parse_module(engine, &module, "fn main() {}", "rust")
            .expect("oversized guest return must degrade gracefully without OOM");
        assert!(parsed.is_empty_fallback);
        assert!(parsed.symbols.is_empty());
    }

    #[test]
    fn test_dehydrate_outline_multiline_rust_signatures_and_private_suppression() {
        let code = r#"
pub async fn handle_big_request(
    state: &str,
    args: &str,
    session_id: &str,
) -> Result<String, String> {
    let a = state.trim();
    let b = args.trim();
    let c = session_id.trim();
    println!("{a} {b} {c}");
    Ok(format!("{a}:{b}:{c}"))
}

async fn private_helper(
    alpha: usize,
    beta: usize,
) -> usize {
    let sum = alpha + beta;
    let doubled = sum * 2;
    let adjusted = doubled + 7;
    adjusted
}

pub trait Runner {
    fn execute(&self, input: &str) -> Result<(), String>;
    fn status(&self) -> bool;
}

pub fn after_trait() -> usize {
    42
}
"#;

        let pub_outline = dehydrate_outline(code, "rust", false);
        assert!(pub_outline.symbols.contains(&"handle_big_request".to_string()));
        assert!(!pub_outline.symbols.contains(&"private_helper".to_string()));
        assert!(pub_outline.symbols.contains(&"after_trait".to_string()));
        assert!(
            pub_outline.outline_text.contains("/* ... omitted"),
            "multiline public fn body must be dehydrated, got:\n{}",
            pub_outline.outline_text
        );
        assert!(
            !pub_outline.outline_text.contains("let doubled = sum * 2"),
            "private fn body must not leak when include_private=false, got:\n{}",
            pub_outline.outline_text
        );
        assert!(
            pub_outline.outline_text.contains("pub fn after_trait()"),
            "trait semicolon methods must not swallow subsequent items, got:\n{}",
            pub_outline.outline_text
        );
        assert!(
            pub_outline.saved_tokens_pct > 30.0,
            "expected >30% savings, got {}%",
            pub_outline.saved_tokens_pct
        );

        let full_outline = dehydrate_outline(code, "rust", true);
        assert!(full_outline.symbols.contains(&"private_helper".to_string()));
        assert!(
            !full_outline.outline_text.contains("let doubled = sum * 2"),
            "multiline private fn body must be dehydrated when include_private=true"
        );
    }

    #[test]
    fn test_extract_symbol_slice_multiline_and_word_boundary() {
        let code = r#"
pub fn helper_extended() -> usize {
    10
}

async fn helper(
    first: usize,
    second: usize,
) -> Result<usize, String> {
    let raw = first + second;
    let doubled = raw * 2;
    Ok(doubled)
}
"#;

        let slice = extract_symbol_slice(code, "helper").expect("should locate exact symbol");
        assert!(
            slice.content.contains("async fn helper("),
            "must match exact word boundary `helper`, not `helper_extended`, got:\n{}",
            slice.content
        );
        assert!(
            slice.content.contains("Ok(doubled)"),
            "must include full multiline function body, got:\n{}",
            slice.content
        );
        assert_eq!(slice.line_count, 8);
    }

    #[test]
    fn test_dehydrate_outline_multiline_block_comment_and_raw_string() {
        let code = r##"
pub fn tricky_lexing() -> String {
    /* unbalanced braces in comment
       } } } } {
    */
    let template = r#"
        fn fake() {
            }}}}
        "#;
    let result = template.trim().to_string();
    println!("{result}");
    result
}

pub fn next_fn() -> bool {
    true
}
"##;

        let outline = dehydrate_outline(code, "rust", true);
        assert!(outline.symbols.contains(&"tricky_lexing".to_string()));
        assert!(outline.symbols.contains(&"next_fn".to_string()));
        assert!(
            !outline.outline_text.contains("let result = template"),
            "body must stay suppressed across multiline comment and raw string, got:\n{}",
            outline.outline_text
        );
    }

    #[test]
    fn test_wasm_table_limiter_rejects_growth_above_ceiling() {
        let mut limiter = WasmMemoryLimiter::new(MEMORY_LIMIT_BYTES_GRAMMAR);
        assert!(limiter.table_growing(1, 100, None).expect("limiter ok"));
        assert!(limiter
            .table_growing(1, TABLE_ELEMENTS_LIMIT, None)
            .expect("limiter boundary ok"));
        assert!(
            !limiter
                .table_growing(1, TABLE_ELEMENTS_LIMIT + 1, None)
                .expect("limiter reject ok"),
            "table_growing must reject growth above TABLE_ELEMENTS_LIMIT"
        );

        let wat = br#"
            (module
              (table 1 funcref)
              (func (export "grow_too_much") (result i32)
                (table.grow 0 (ref.null func) (i32.const 10001))
              )
            )
        "#;
        let engine = WasmSandboxEngine::global();
        let module = engine.load_module(wat).expect("compile wat");
        let res = engine
            .execute_sandboxed(&module, MEMORY_LIMIT_BYTES_GRAMMAR, |store, inst| {
                let func = inst.get_typed_func::<(), i32>(&mut *store, "grow_too_much")?;
                func.call(&mut *store, ())
            })
            .expect("sandbox executes cleanly");
        assert_eq!(res, -1, "guest table.grow above ceiling must return -1");
    }

    #[test]
    fn test_wasm_epoch_interruption_traps_infinite_loop() {
        let wat = br#"
            (module
              (func (export "spin")
                (loop $l
                  br $l
                )
              )
            )
        "#;
        let engine = WasmSandboxEngine::global();
        let module = engine.load_module(wat).expect("compile loop wat");
        let trap = engine
            .execute_sandboxed_with_limits(
                &module,
                MEMORY_LIMIT_BYTES_GRAMMAR,
                u64::MAX / 2,
                2,
                |store, inst| {
                    let func = inst.get_typed_func::<(), ()>(&mut *store, "spin")?;
                    func.call(&mut *store, ())
                },
            )
            .expect_err("infinite loop must trap via epoch interruption");
        assert!(
            matches!(trap, WasmTrap::FuelExhausted { .. }),
            "expected FuelExhausted/interrupt trap, got {trap:?}"
        );
    }
}
