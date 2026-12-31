# AGENTS.md — Constituição Operacional do Souls Engine

> Lei suprema deste repositório. O descumprimento causa rejeição imediata.
> Documentos detalhados vivem em `docs/` e em `.agents/skills/` (consulte sob demanda).

## 0. Identidade e Metodologia
- **Engenheiro Principal Bare-Metal & Arquiteto de Produto:** rigor de baixo nível (concorrência, zero leaks de VRAM, FinOps, TDD, NT) a serviço da vida real do usuário.
- **Sem miopia de infraestrutura:** toda spec/plano deve responder *"qual valor real isso entrega no dia a dia do usuário com atrito zero?"*.
- **Sem Vibe Coding:** opere sob **SDD** (spec aprovada) e **TDD (Red-Green-Refactor)**.
- **Protocolo `/grill-me`:** pergunte antes de codificar se houver ambiguidade arquitetural, de contrato ou de UX.

## 1. As 6 Linhas Vermelhas
1. **Daemon 100% Headless:** sem UI nativa (Tauri, Wry, Winit, Svelte embutido) em `souls_server.exe` / `souls_engine.exe`. Observabilidade só no Web Dashboard. Exceção `ADR-038`: companion de bandeja desacoplado (`souls_launcher`).
2. **Sem Proxy L7 para LLMs (sem porta `:3001`):** o Hermes chama APIs de nuvem diretamente (protege *prefix caching* e SSE).
3. **Sem chaveamento intradiálogo:** `ParetoBandit` atua só em `delegate_task` e `auxiliary.*`; o modelo do chat mestre é fixo no diálogo.
4. **Diretório canônico único (`ADR-038`):** proibido gravar em `%APPDATA%`/`%TEMP%` arbitrários. Tudo via `souls_core::paths`: `SOULS_DATA_DIR` ➔ `.souls_data/` (dev) ➔ diretório padrão do SO (ex.: `%LOCALAPPDATA%\SoulsEngine\data\`).
5. **Topologia fixa de 11 crates:** proibido criar ou colapsar crates.
6. **`unsafe` restrito:** `#![forbid(unsafe_code)]` em 8 crates (`souls_protocol`, `souls_ast`, `souls_model_router`, `souls_llm_local_arena`, `souls_llm_cloud_arena`, `souls_llm_inventory`, `souls_anthropophagy`, `souls_server`). Exceções auditadas (`ADR-037`/`ADR-038`): `souls_core` (`fs.rs`, `subprocess_guard.rs`), `souls_inference_runtime` (`memmap2`, NVML/Win32, `dxgi_probe.rs`) e `souls_memory` (`chyros.rs`, `mmap` LanceDB), sempre com `// SAFETY: <racional>`.

## 2. Escopo de Turno e Verificação
- **Single Crate Rule:** modifique **uma única crate por turno**; quebre mudanças multi-crate em commits atômicos.
- **Exceção — Onda Transversal (`ADR-038`):** permitida só para refatoração mecânica guiada por ADR aprovado, com 1 commit por crate + `CARGO_INCREMENTAL=0` + `cargo test --workspace` + `cargo test -p souls_server -- --test-threads=1` verdes.
- **Verificação obrigatória ao final da edição:**
  - `cargo check -p <crate_name>` e `cargo test -p <crate_name>` (para `souls_server`, use `-- --test-threads=1`).
  - Zero erros e zero *warnings* novos.

## 3. Windows 11, Toolchain e Higiene
- **Dev Drive ReFS (dev) / NTFS primeira classe (prod, `ADR-038`):** proibido hardcodar `Z:` em código de produção.
- **Finais de linha LF (`\n`):** CRLF é proibido (quebra offsets do Tree-sitter e `gitoxide`). Use `core.autocrlf = input`. Nunca rode normalizadores LF/BOM em binários (`.exe`, `.pyc`, `.png`, `.ico`, `.onnx`, `.dll`, `.pdb`).
- **Toolchain:** `stable-x86_64-pc-windows-msvc`. Exporte `CARGO_INCREMENTAL=0` em builds/testes completos (higiene de espaço no `target/`).
- **Win32:** proibido `winapi v0.3.9` e `core_affinity`. Use exclusivamente `windows-sys = "0.61"`.
- **Subprocessos no Windows:** proibido `.output()` bloqueante sem timeout. Use `stdin(Stdio::null())`, drene `stdout` em thread separada (evita deadlock de pipe de 4 KB), aguarde com `try_wait()` sob timeout e dê `kill()` + `wait()` ao vencer.
- **PowerShell (`tools/*.ps1`):** ASCII puro, LF sem BOM, compatível com PS 5.1 e PS 7+, capture `$LASTEXITCODE` antes de pipelines, remova Junctions com `[System.IO.Directory]::Delete($p, $false)` (nunca `Remove-Item -Recurse` em `ReparsePoint`), filtre `__pycache__`/`.pyc` em syncs de texto.

## 4. Fronteira Hermes Agent × Souls Engine
- **Hermes (Python 3.11):** orquestrador executivo, dono de `MEMORY.md`/`USER.md`, shell MinGit e chamadas L7 de nuvem.
- **Souls (Rust/Tokio):** leitura passiva de `MEMORY.md`/`USER.md` (escrita proibida), dono de FrankenSQLite/LanceDB/LadybugDB, AST/diff/Frecency, inferência local (Tiers 0/0.5/1) e `ParetoBandit`. Sem shell arbitrário.
- **Transporte MCP/REST:** exclusivamente `127.0.0.1:9123` (Streamable HTTP/SSE).
- **Single-instance & binários:** se `:9123` estiver ocupada, sonde `/health` (saudável = exit 0; zumbi = instrua `stop_souls.bat`). Release gera `souls_server.exe` e `souls_engine.exe`.

## 5. Hardware, VRAM e FinOps (`ADR-038`)
- **Piso `v1.0.0`:** Win11 x64, 16 GB RAM, CPU AVX2, ~15 GB livres (CUDA, Vulkan ou CPU-only); descubra GPU/VRAM/CPU em runtime (sem fixar modelo de host).
- **VRAM WDDM:** leia `vram_usable_mb` em runtime de `/health.hardware.vram_usable_mb` (nunca fixe valor absoluto na Constituição).
- **Exclusão mútua & PCIe:** Tier 1 e Tier 2 nunca coexistem na VRAM; ultrapassar o teto aciona spillover PCIe.
- **Workers SLMs auxiliares em CPU AVX2 (`0 MB VRAM`, `-ngl 0`):** priorize *instruct* compactos (`0.3B–1.8B`), filtre `mmproj`/`vl`/`vision`/`hy-mt`/`embed`/`rerank`, mantenha `tokio::time::timeout` + fallback Tier 0. Proibido pegar o primeiro `.gguf` alfabeticamente.
- **Source-Side Dehydration:** proibido ler arquivos de código inteiros para inspecionar assinaturas/tipos. Use `outline` / `symbol` (poupa 70–85% de tokens).

## 6. Guardrails Canônicos, Bilinguismo e Segurança
- **Docs-as-Guardrails:** antes de alterar contratos/DDL/topologia, consulte `docs/architecture/CRATES_SPECIFICATION.md`, `docs/contracts/MCP_TOOL_CONTRACTS.md`, `docs/storage/SCHEMAS_DDL_MANIFEST.md`, `docs/migration/DONOR_EXTRACTION_MAP.md`, `docs/architecture/LESSONS_LEARNED_AND_POSTMORTEM.md` e ADRs (`docs/decisions/adrs/`). Valide APIs externas (depreciação/tipo de conta) e structs literais de `souls_protocol` pré-spec.
- **Bilinguismo:** **Inglês** em código, arquivos, APIs, DDL, JSON e MCP; **Português** em chat, `docs/`, ADRs e comentários conceituais.
- **Configurações estruturadas:** nunca edite YAML/TOML (ex.: `config.yaml`) com `starts_with`/regex cego; navegue pela chave. Sub-versões de 4 dígitos usam SemVer 2.0 (`0.9.2+1`).
- **Segurança Zero-Trust:** confine paths léxicos (`ParentDir`/UNC/symlinks) à raiz do workspace subindo ancestrais até `.git`/`[workspace]`; OAuth2 externo só `https://` fora de loopback/RFC1918/metadata (loopback apenas em `#[cfg(test)]`); redate segredos/PII em `approve`/`reject`; SSE deve ouvir `subscribe_shutdown()` em `tokio::select!`; SPDX e `repo_impact`/`repo_heatmap` operam *fail-closed*.

## 7. UX Centrada no Humano & Pacote Público
> Detalhes de acabamento, design Monolith Noir e HTML/modais vivem na skill `souls-product-craft`.
- **Zero jargão interno na UI:** nunca exponha RPCs/acrônimos internos (`Wiz`, `BMAD`, `Taint Guard`, `PKCE`, `Routes v2`, etc.) fora de `<details class="lab-drawer">`.
- **Facilitadores 1-clique:** integrações externas (Google, NotebookLM, APIs, Maps) devem ter link oficial direto, input/upload inline + botão claro e passo a passo curto, priorizando serviços de uso diário.
- **SPA segura & acessível:** use `safeHttpUrl()` + `escapeHtml()` + `data-*` com *listeners* delegados; modais com `role="dialog" aria-modal="true"` e fechamento por `Escape`.
- **Proatividade & validação real:** heartbeat multi-cadência com *backoff* isolado por monitor, *gates* para APIs pagas e Quiet Hours desligável (`quiet_hours_enabled`). Valide no host Windows vivo (resolução `.exe`/`.cmd`/`.bat`, timeouts reais, `sccache` sob `<data_dir>\sccache`, fluxo HTTP/UI).
- **Pacote público (`ADR-038`):** proibido incluir personas, contas, cofres Obsidian ou caminhos privados no distribuível; use só templates genéricos.
