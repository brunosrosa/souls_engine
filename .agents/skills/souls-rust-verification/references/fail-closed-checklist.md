# Checklist Fail-Closed — Segurança de Fronteira (Souls Engine)

> Referência de 1 nível para [`souls-rust-verification`](../SKILL.md).
> Cada item está ancorado em módulos reais das **11 crates** — valide com testes negativos e 1 teste de sabotagem antes de aprovar mudanças nessa fronteira.

## 1. SQLite Sidecars & Hard-Links / Reparse Points (`souls_memory`)

Arquivos de estado críticos incluem o banco principal **e todos os sidecars**:
- `.db`
- `.db-wal`
- `.db-shm`
- `.db-journal`

**Arquivos reais a auditar:** `crates/souls_memory/src/chyros.rs`, `sqlite.rs`, `snapshot.rs`.

Checklist:
- [ ] Antes de abrir, copiar, restaurar, fazer backup ou remover qualquer `.db`, `.db-wal`, `.db-shm` ou `.db-journal`, verifique se o path **não** é symlink nem reparse point (`FILE_ATTRIBUTE_REPARSE_POINT` no Windows via `windows-sys`, `symlink_metadata()` em geral).
- [ ] Verifique a contagem de hard-links (`nlink == 1` via `number_of_links` / `FileInformation`) quando a operação for destrutiva, de backup/snapshot ou em diretório compartilhado — falhe fechado se `nlink > 1` (evita sobrescrita/exfiltração de arquivo alvo externo).
- [ ] Garanta confinamento léxico à pasta canônica resolvida por `souls_core::paths::db_dir()` (sem `ParentDir`, UNC arbitrário ou drive hardcoded).
- [ ] Em teardown de testes, remova explicitamente `.db`, `.db-wal`, `.db-shm` e `.db-journal` somente dentro de `TempDir` isolado.

## 2. Extração ZIP & Anti-Zip-Bomb (`souls_llm_inventory`)

**Arquivo real a auditar:** `crates/souls_llm_inventory/src/runtime_manager.rs` (`extract_zip_safe`).

Estado verificado: `extract_zip_safe` já bloqueia *Zip Slip* via `entry.enclosed_name()`, mas ainda usa `std::io::copy(&mut entry, &mut out_file)` sem limites de descompressão.

Checklist:
- [ ] Manter `entry.enclosed_name()` obrigatório (rejeitar `None` como travessia de path).
- [ ] Limitar a **contagem máxima de entradas** no arquivo ZIP (ex.: contra archives com milhões de entradas vazias).
- [ ] Limitar em **streaming** (`entry.take(max_entry_bytes + 1)`) o tamanho descomprimido real por entrada **e** o total acumulado — **não** confie apenas no campo de header `entry.size()` (forjável).
- [ ] **Calibração para usuários finais:** derive os tetos a partir do **tamanho real dos runtimes legítimos baixados** (ex.: binários `llama.cpp` CUDA/Vulkan + DLLs), com folga explícita e documentada. **Proibido** impor um teto arbitrariamente pequeno que quebre downloads legítimos de usuários.
- [ ] Impor teto de **razão de compressão** (com exceção controlada para arquivos pequenos/esparsos legítimos abaixo de um mínimo de bytes).
- [ ] Bloquear symlinks / modos de entrada especiais em plataformas que os suportem.
- [ ] Incluir teste negativo com ZIP malicioso sintético (alta razão de compressão / Zip Slip) e validar remoção parcial segura em erro.

## 3. Sandbox Wasmtime (`souls_ast`)

**Arquivo real a auditar:** `crates/souls_ast/src/treesitter.rs` (`WasmSandboxEngine`, `WasmMemoryLimiter`, `FUEL_LIMIT`).

Estado verificado: já configura `consume_fuel(true)` (`FUEL_LIMIT = 10_000_000`), `max_wasm_stack(1 MiB)` e `memory_growing` limitado a `16 MiB`; porém `table_growing` retorna `Ok(true)` sem teto.

Checklist:
- [ ] Manter `consume_fuel(true)` e `max_wasm_stack(...)` ativos no `Config`.
- [ ] Manter teto estrito em `ResourceLimiter::memory_growing`.
- [ ] Impor teto explícito em `ResourceLimiter::table_growing` (não retornar `Ok(true)` irrestrito).
- [ ] Avaliar `epoch_interruption(true)` como defesa adicional em profundidade para execuções longas sob contenção de CPU.
- [ ] Garantir testes cobrindo `WasmTrap::FuelExhausted`, `WasmTrap::Oom` e `WasmTrap::Unreachable` sem derrubar o runtime Tokio.

## 4. HashDoS, Headers HTTP/1.1 & Limites no Transporte MCP (`souls_server`)

**Arquivo real a auditar:** `crates/souls_server/src/mcp/transport.rs` (além da configuração do router Axum / `hyper`).

Estado verificado: handlers recebem `HeaderMap` e `Query<HashMap<String, String>>` (`std::collections::HashMap` com `RandomState`/SipHash por padrão).

Checklist:
- [ ] Nunca substituir `RandomState`/SipHash por hasher não-criptográfico em mapas populados por entrada externa (headers, query params, chaves JSON MCP).
- [ ] Configurar `DefaultBodyLimit` explícito nas rotas `/mcp` e `/messages` (responder HTTP `413` quando excedido).
- [ ] Validar/limitar contagem e tamanho de headers HTTP/1.1 relevantes (ex.: `Mcp-Session-Id`) e tamanho máximo de query params (`sessionId`), respondendo `400`/`431` *fail-closed* quando excedidos.
- [ ] Redatar segredos/PII em logs de erro HTTP/MCP (nunca logar payload bruto ou header de autorização).
- [ ] Confirmar que SSE escuta `subscribe_shutdown()` dentro de `tokio::select!`.

## 5. Regra Geral para Saída de Subagentes e Erros

- Em qualquer falha *fail-closed*, retornar erro tipado (`thiserror = "2"`) e JSON compacto sem ruído quando consumido por subagentes ou scripts.
- Nunca silenciar falhas de verificação com `unwrap_or_default()` em fronteiras de segurança.
