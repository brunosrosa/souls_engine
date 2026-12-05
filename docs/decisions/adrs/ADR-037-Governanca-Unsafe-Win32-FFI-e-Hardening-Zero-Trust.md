# ADR-037: Governança de `#![forbid(unsafe_code)]`, Exceção Win32 FFI (`souls_core`) e Hardening Zero-Trust (`v0.9.5`)

> **STATUS:** `ACCEPTED & IMPLEMENTED` (`v0.9.5`)
> **DATA:** 2026-12-04
> **CRATES DIRETAMENTE REGIDAS:** Todas as 11 crates canônicas (`souls_protocol`, `souls_core`, `souls_ast`, `souls_memory`, `souls_inference_runtime`, `souls_model_router`, `souls_llm_local_arena`, `souls_llm_cloud_arena`, `souls_llm_inventory`, `souls_anthropophagy`, `souls_server`) + SPA Web Dashboard & Scripts Operacionais
> **RELAÇÃO COM ADRs ANTERIORES:** `ADR-004` (Termodinâmica VRAM / WDDM), `ADR-005` (Dev Drive ReFS), `ADR-010` (Topologia de 11 Crates), `ADR-012` (SPA Single-Binary Modular), `ADR-026` (Switchboard MCP), `ADR-030` (Google Life Hub), `ADR-036` (Souls Anthropophagy).

---

## 1. Contexto e Auditoria Adversarial (Zero-Trust Full-Repo Review)

A auditoria clínica completo do repositório (`Turnos T1–T15`) revelou duas necessidades estruturais para garantir integridade formal da constituição do workspace e blindagem operacional contra superfícies de risco:

1. **Divergência entre Regra Constitucional e FFI Win32 Real:** A Linha Vermelha #6 citava exceções delimitadas de `unsafe` apenas em `souls_inference_runtime` e `souls_memory`, porém a crate `souls_core` já requeria chamadas Win32 FFI via `windows-sys = "0.59"` para **Block Cloning Copy-on-Write em ReFS** (`src/fs.rs`) e **confinamento de processos filhos via Job Objects** (`src/subprocess_guard.rs`). Ao mesmo tempo, as demais 8 crates não precisam de `unsafe` em absolutamente nenhum caminho de código.
2. **Lacunas de Hardening e Governança:** Necessidade de tornar o firewall SPDX fail-closed também para repositórios sem licença identificável (`Unknown`), bloquear SSRF em `api_base_override`, eliminar comandos arbitrários de CLI (`AgenticCliKind::Custom`), tornar persistente e vinculante a governança de ferramentas MCP, substituir mocks/resíduos PII por lógica determinística real e garantir desligamento cooperativo sem perda de estado.

---

## 2. Decisão Arquitetural

### 2.1 Matriz Canônica de `#![forbid(unsafe_code)]` (8 Crates 100% Safe + 3 Exceções Auditadas)

| Categoria | Crates | Escopo Exato & Justificativa `// SAFETY:` |
|---|---|---|
| **100% Safe (`#![forbid(unsafe_code)]` na raiz)** | `souls_protocol`, `souls_ast`, `souls_model_router`, `souls_llm_local_arena`, `souls_llm_cloud_arena`, `souls_llm_inventory`, `souls_anthropophagy`, `souls_server` | `0` blocos `unsafe`. Proibido remover `#![forbid(unsafe_code)]` da raiz de qualquer uma dessas 8 crates. |
| **Exceção Auditada 1: `souls_core`** | `src/fs.rs`, `src/subprocess_guard.rs` | Exclusivamente Win32 FFI via `windows-sys = "0.59"` para Block Cloning ReFS (`CreateFileW`, `GetFileSizeEx`, `SetFilePointerEx`, `SetEndOfFile`, `DeviceIoControl` com `FSCTL_DUPLICATE_EXTENTS_TO_FILE`, `CloseHandle`) e `WindowsJobGuard` (`CreateJobObjectW`, `SetInformationJobObject` com `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`, `OpenProcess`, `AssignProcessToJobObject`, `CloseHandle`). Submódulos de lógica pura (`google_bridge/*`, `harness/*`) permanecem protegidos por `#![forbid(unsafe_code)]` / `#[forbid(unsafe_code)]`. |
| **Exceção Auditada 2: `souls_inference_runtime`** | `src/gguf_mmap.rs`, `src/padder.rs`, `src/nvml.rs` | Leitura GGUF zero-copy via `memmap2::Mmap::map` sobre arquivos imutáveis e telemetria Win32 FFI via `windows-sys = "0.59"` (`RegOpenKeyExW`, `RegQueryValueExW`, `RegCloseKey`, `GlobalMemoryStatusEx`, `GetLastInputInfo`, `GetTickCount64`, `CreateToolhelp32Snapshot`, `Process32FirstW`, `Process32NextW`). |
| **Exceção Auditada 3: `souls_memory`** | `src/chyros.rs`, integração `LanceDB mmap` | Substituição atômica Win32 (`MoveFileExW` + `GetLastError` via `windows-sys = "0.59"`) em `chyros.rs` e mapeamento colunar `mmap` gerenciado pelo LanceDB. |

Todo bloco `unsafe`, `unsafe fn` ou `unsafe impl` nas 3 crates excepcionais **deve** ser precedido por comentário `// SAFETY: <racional>` explicitando pré-condições de ponteiros, handles e invariantes de vida.

### 2.2 Contratos de Hardening Zero-Trust (`v0.9.5`)

1. **Firewall SPDX Fail-Closed para `Unknown`:**
   - Repositórios cuja licença não possa ser classificada com segurança (`SpdxPolicy::Unknown`) recebem o mesmo bloqueio de extração direta de código aplicado a `CopyleftViral` e `Restrictive`, tanto no Bloco 5 do Sintetizador (`souls_anthropophagy`) quanto na ponte de promoção (`souls_memory::anthropophagy_bridge`).
   - Apenas referência conceitual (clean-room) ou reclassificação manual explícita após auditoria humana permite absorção de código.
2. **Guarda Anti-SSRF para `api_base_override`:**
   - `sanitize_api_base_override` (`souls_server::google_hub`) rejeita qualquer override fora de modo de teste ou que não seja URL HTTP estritamente em loopback (`127.0.0.1`, `localhost`, `[::1]`) sem credenciais (`@`/userinfo). Aplicado em todos os construtores, matches diretos e payloads do BMAD Inbox.
3. **Allowlist Fechada de CLIs Agênticos:**
   - `AgenticCliKind::Custom` foi removido; execuções externas agênticas são restritas exclusivamente a `agy` (`antigravity`), `claude` e `codex`, com confinamento estrito do diretório de trabalho via `resolve_workspace_path` dentro de `Z:\souls_engine\`.
4. **Governança Persistente & Vinculante de Ferramentas MCP (`McpGovernanceStore`):**
   - Estado persistido atomicamente em `Z:\souls_engine\.souls_data\config\mcp_governance.json` (isolado em memória durante testes via `create_test_state()`).
   - Endpoints `GET/POST /api/v1/mcp/governance` e campo `governance` em `/api/v1/tools/catalog`.
   - O despachante MCP aplica o filtro de governança tanto em `tools/list` quanto em `tools/call` (retornando erro JSON-RPC `-32010`), e a UI SPA realiza rollback real de estado caso a persistência falhe.
5. **Confinamento de Processos, Redação de PII, Shutdown Cooperativo e Telemetria Live:**
   - Remoção de chamadas `.output()` sem timeout (ex.: `git` em `tools_extended.rs` encapsulado por `run_bounded_git_command` com `SubprocessGuard` + `WindowsJobGuard` + dreno concorrente de `stdout`/`stderr`).
   - Redação de tokens em listagens públicas (`GET /api/v1/inbox/proposals*`) e redator PII genérico em Rust puro (CPF, CNPJ, telefone BR, e-mail, nomes rotulados, CRM, laboratório, banco) sem dados pessoais hardcoded.
   - Sinal cooperativo `shutdown_tx`/`shutdown_rx` conectado a todos os loops em segundo plano (incluindo o loop periódico de 2s do Watchdog NVML para `router.set_gpu_telemetry(...)`) e streams SSE, preservando `ConnectionGuard` ativo por todo o tempo de vida do stream.

---

## 3. Consequências

- **Positivas:** Elimina `unsafe` não governado em 8 crates, formaliza os limites mínimos no kernel Windows NT nas 3 crates de sistema/runtime, fecha vetores SSRF/injeção/vazamento de token e garante aderência estrita entre documentação (`AGENTS.md`, `README.md`, `docs/`) e código compilado.
- **Invariante:** Qualquer futura expansão de FFI em `souls_core`, `souls_inference_runtime` ou `souls_memory` exige atualização explícita deste ADR antes do merge.
