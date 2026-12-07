#![forbid(unsafe_code)]
//! Idempotent LLM Wiki scaffolder (`ADR-038`).
//!
//! Creates a clean Karpathy-style LLM Wiki workspace compatible with:
//! - Hermes Agent official `llm-wiki` skill (`SCHEMA.md`, `index.md`, `log.md` at root)
//! - Obsidian Vault & Obsidian Bases (`_schema/bases/*.base`, `_schema/templates/*.md`)
//! - Souls Engine L3 hippocampus (`souls_memory::wiki_sync` scanning `wiki/`)
//!
//! Never overwrites existing user files. All generated files use strict LF (`\n`).

use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

/// Summary returned after provisioning or verifying an LLM Wiki directory.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct LlmWikiProvisionReport {
    pub root_dir: String,
    pub created_dirs: Vec<String>,
    pub created_files: Vec<String>,
    pub existing_files_preserved: Vec<String>,
}

const REQUIRED_SUBDIRS: [&str; 13] = [
    "raw/articles",
    "raw/papers",
    "raw/transcripts",
    "raw/assets",
    "staging/inbox",
    "wiki/concepts",
    "wiki/entities",
    "wiki/syntheses",
    "wiki/daily",
    "_schema/templates",
    "_schema/bases",
    "assets",
    ".obsidian",
];

fn normalize_lf(content: &str) -> String {
    content.replace("\r\n", "\n")
}

fn ensure_file_if_missing(
    root: &Path,
    rel_posix: &str,
    content: &str,
    report: &mut LlmWikiProvisionReport,
) -> std::io::Result<()> {
    let full = root.join(rel_posix.replace('/', std::path::MAIN_SEPARATOR_STR));
    if full.exists() {
        report.existing_files_preserved.push(rel_posix.to_string());
        return Ok(());
    }
    if let Some(parent) = full.parent() {
        fs::create_dir_all(parent)?;
    }
    let clean = normalize_lf(content);
    fs::write(&full, clean.as_bytes())?;
    report.created_files.push(rel_posix.to_string());
    Ok(())
}

fn render_schema_md(owner_label: Option<&str>) -> String {
    let owner_line = owner_label
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| format!("- **Titular:** {s}\n"))
        .unwrap_or_default();

    format!(
        "# SCHEMA.md — Constituição da LLM Wiki

Esta pasta é uma base de conhecimento viva em Markdown compatível com a skill **llm-wiki** do Hermes Agent, com **Obsidian Bases** (`.base`) e com a memória L3 do **Souls Engine**.
{owner_line}
## Estrutura de Camadas

- `raw/` — **Fontes imutáveis** (artigos, PDFs, transcrições). O agente lê, nunca sobrescreve.
- `staging/inbox/` — **Caixa de entrada** para capturas rápidas antes da curadoria.
- `wiki/` — **Conhecimento compilado e interligado** (`concepts/`, `entities/`, `syntheses/`, `daily/`). Sincronizado automaticamente no Hipocampo L3 do Souls Engine.
- `_schema/` — Moldes (`templates/`) e visões estruturadas do Obsidian Bases (`bases/`).
- `.obsidian/` — Configurações locais do Obsidian (ignoradas pelo LLM e pelo sync L3).

## Três Loops de Manutenção

1. **Ingest (Ingestão):** Leia novas fontes em `raw/` ou `staging/inbox/`, extraia entidades e conceitos, crie ou atualize páginas em `wiki/` com `[[wikilinks]]`, cite as fontes em `sources:` e atualize `index.md` + `log.md`.
2. **Query (Consulta):** Consulte primeiro `index.md` e navegue pelas notas conectadas via `[[wikilinks]]` ou pelo Hipocampo L3 do Souls Engine. Quando uma resposta gerar síntese relevante, salve em `wiki/syntheses/`.
3. **Lint (Jardinagem):** Revise periodicamente links quebrados, notas órfãs e contradições entre páginas antigas e novas.

## Contrato de Frontmatter YAML

```yaml
---
id: \"exemplo-conceito\"
type: concept # concept | entity | synthesis | source | daily
status: seed # seed | growing | evergreen | deprecated
aliases: []
tags: []
sources: []
created: \"YYYY-MM-DD\"
updated: \"YYYY-MM-DD\"
curated_by: hybrid # hermes | human | hybrid
privacy: standard # standard | pseudonymized | local_only
---
```

## Guardrails de Concorrência & Privacidade

- **Trava Humana (`<!-- human-lock -->` / `curated_by: human`):** Notas marcadas assim pertencem à curadoria manual; o agente não deve reescrevê-las sem confirmação explícita.
- **3 Níveis de Privacidade (`privacy:`):**
  - `standard`: roteamento normal com nuvem econômica.
  - `pseudonymized`: passa pela **Alfândega Reversível** (`[TITULAR]`, `[CPF_1]`, `[BANCO_1]`) antes de ir apenas para provedores pagos (nunca `:free`).
  - `local_only`: processamento 100% local no seu computador, sem envio externo.
"
    )
}

fn render_index_md(owner_label: Option<&str>) -> String {
    let heading = owner_label
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| format!("# Índice Mestre — LLM Wiki ({s})"))
        .unwrap_or_else(|| "# Índice Mestre — LLM Wiki".to_string());

    format!(
        "{heading}

Mapa de navegação de baixo custo para você, o Obsidian e o Hermes Agent.

## Visões Estruturadas (Obsidian Bases)

- [[_schema/bases/conhecimento.base|Base Geral de Conhecimento]]
- [[_schema/bases/entidades.base|Diretório de Entidades]]

## Conceitos (`wiki/concepts/`)

_Nenhum conceito compilado ainda. Adicione fontes em `staging/inbox/` ou `raw/` e peça ao agente para ingerir._

## Entidades (`wiki/entities/`)

_Nenhuma entidade catalogada ainda._

## Sínteses & Decisões (`wiki/syntheses/`)

_Nenhuma síntese registrada ainda._

## Registros Diários (`wiki/daily/`)

_Sem registros diários ainda._
"
    )
}

fn render_log_md() -> &'static str {
    "# Histórico da LLM Wiki (`log.md`)

Registro cronológico em modo append-only das operações de **Ingest**, **Query** e **Lint**.

- Inicialização estrutural concluída pelo **Souls Engine** (`SCHEMA.md`, `index.md`, `raw/`, `staging/inbox/`, `wiki/`, `_schema/templates/`, `_schema/bases/`).
"
}

fn render_tpl_concept() -> &'static str {
    "---
id: \"{{title}}\"
type: concept
status: seed
aliases: []
tags: []
sources: []
created: \"{{date}}\"
updated: \"{{date}}\"
curated_by: hybrid
privacy: standard
---

# {{title}}

## Síntese Central

Resuma a ideia principal em 2 a 4 frases claras.

## Conexões na Wiki

- Relacionado a: [[index]]

## Evidências & Referências

- Fonte: 
"
}

fn render_tpl_entity() -> &'static str {
    "---
id: \"{{title}}\"
type: entity
status: seed
aliases: []
tags: []
sources: []
created: \"{{date}}\"
updated: \"{{date}}\"
curated_by: hybrid
privacy: standard
---

# {{title}}

## Papel & Contexto

Quem ou o que é esta entidade (pessoa, projeto, empresa, livro, ferramenta) e por que importa aqui.

## Relações Conhecidas

- [[index]]

## Registro Cronológico

- {{date}}: Nota criada.
"
}

fn render_tpl_synthesis() -> &'static str {
    "---
id: \"{{title}}\"
type: synthesis
status: growing
aliases: []
tags: []
sources: []
created: \"{{date}}\"
updated: \"{{date}}\"
curated_by: hermes
privacy: standard
---

# {{title}}

## Pergunta ou Tese

Qual problema, análise ou decisão esta síntese resolve.

## Conclusões Principais

1. 

## Fontes & Conceitos Ligados

- [[index]]
"
}

fn render_tpl_source() -> &'static str {
    "---
id: \"{{title}}\"
type: source
status: seed
aliases: []
tags: [source]
sources:
  - \"raw/articles/\"
created: \"{{date}}\"
updated: \"{{date}}\"
curated_by: hybrid
privacy: standard
---

# {{title}}

## Resumo Objetivo

Pontos-chave extraídos da fonte original sem distorcer os fatos.

## Conceitos & Entidades Extraídos

- 
"
}

fn render_base_conhecimento() -> &'static str {
    "filters:
  and:
    - file.inFolder(\"wiki\")
    - file.ext == \"md\"

properties:
  note.type:
    displayName: Tipo
  note.status:
    displayName: Maturidade
  note.curated_by:
    displayName: Curadoria
  note.privacy:
    displayName: Privacidade
  note.updated:
    displayName: Atualizado

views:
  - type: table
    name: \"Tabela Geral\"
    order:
      - file.name
      - note.type
      - note.status
      - note.curated_by
      - note.privacy
      - note.updated
  - type: table
    name: \"Em Crescimento\"
    filters:
      and:
        - 'note.status == \"growing\"'
    order:
      - file.name
      - note.type
      - note.curated_by
      - note.updated
  - type: table
    name: \"Evergreen\"
    filters:
      and:
        - 'note.status == \"evergreen\"'
    order:
      - file.name
      - note.type
      - note.updated
"
}

fn render_base_entidades() -> &'static str {
    "filters:
  and:
    - file.inFolder(\"wiki/entities\")
    - file.ext == \"md\"

properties:
  note.status:
    displayName: Maturidade
  note.curated_by:
    displayName: Curadoria
  note.tags:
    displayName: Tags
  note.updated:
    displayName: Atualizado

views:
  - type: table
    name: \"Entidades (Tabela)\"
    order:
      - file.name
      - note.status
      - note.curated_by
      - note.tags
      - note.updated
  - type: cards
    name: \"Cartões\"
    order:
      - file.name
      - note.status
      - note.tags
"
}

/// Idempotently creates the standard LLM Wiki folder hierarchy, root schema/index/log,
/// note templates, and Obsidian Bases (`.base`) views without overwriting existing user files.
pub fn provision_llm_wiki(
    root: &Path,
    owner_label: Option<&str>,
) -> std::io::Result<LlmWikiProvisionReport> {
    fs::create_dir_all(root)?;

    let mut report = LlmWikiProvisionReport {
        root_dir: root.to_string_lossy().to_string(),
        ..Default::default()
    };

    for sub in REQUIRED_SUBDIRS {
        let dir = root.join(sub.replace('/', std::path::MAIN_SEPARATOR_STR));
        if !dir.exists() {
            fs::create_dir_all(&dir)?;
            report.created_dirs.push(sub.to_string());
        }
    }

    let schema_md = render_schema_md(owner_label);
    let index_md = render_index_md(owner_label);

    ensure_file_if_missing(root, "SCHEMA.md", &schema_md, &mut report)?;
    ensure_file_if_missing(root, "index.md", &index_md, &mut report)?;
    ensure_file_if_missing(root, "log.md", render_log_md(), &mut report)?;

    ensure_file_if_missing(
        root,
        "_schema/templates/tpl-concept.md",
        render_tpl_concept(),
        &mut report,
    )?;
    ensure_file_if_missing(
        root,
        "_schema/templates/tpl-entity.md",
        render_tpl_entity(),
        &mut report,
    )?;
    ensure_file_if_missing(
        root,
        "_schema/templates/tpl-synthesis.md",
        render_tpl_synthesis(),
        &mut report,
    )?;
    ensure_file_if_missing(
        root,
        "_schema/templates/tpl-source.md",
        render_tpl_source(),
        &mut report,
    )?;

    ensure_file_if_missing(
        root,
        "_schema/bases/conhecimento.base",
        render_base_conhecimento(),
        &mut report,
    )?;
    ensure_file_if_missing(
        root,
        "_schema/bases/entidades.base",
        render_base_entidades(),
        &mut report,
    )?;

    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_provision_llm_wiki_creates_structure_with_lf_and_preserves_existing_files() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let root = tmp.path().join("LLM Wiki");

        let first = provision_llm_wiki(&root, Some("Equipe Produto")).expect("first provision");
        assert_eq!(first.created_dirs.len(), REQUIRED_SUBDIRS.len());
        assert_eq!(first.created_files.len(), 9);
        assert!(first.existing_files_preserved.is_empty());

        for rel in [
            "SCHEMA.md",
            "index.md",
            "log.md",
            "_schema/templates/tpl-concept.md",
            "_schema/templates/tpl-entity.md",
            "_schema/templates/tpl-synthesis.md",
            "_schema/templates/tpl-source.md",
            "_schema/bases/conhecimento.base",
            "_schema/bases/entidades.base",
        ] {
            let file_path = root.join(rel.replace('/', std::path::MAIN_SEPARATOR_STR));
            assert!(file_path.is_file(), "missing scaffolded file: {rel}");
            let bytes = fs::read(&file_path).expect("read scaffolded file");
            let txt = String::from_utf8(bytes).expect("valid utf8");
            assert!(
                !txt.contains("\r\n"),
                "scaffolded file {rel} must strictly use LF"
            );
            let lower = txt.to_ascii_lowercase();
            assert!(!lower.contains("bruno"));
            assert!(!lower.contains("rosas"));
            assert!(!lower.contains("obsidian db"));
        }

        // Simulate user manual customization of index.md and verify strict idempotency
        let custom_index = "# Meu Indice Personalizado\n\n- [[wiki/concepts/financas]]\n";
        fs::write(root.join("index.md"), custom_index).expect("customize index.md");

        let second = provision_llm_wiki(&root, None).expect("second provision");
        assert!(second.created_dirs.is_empty());
        assert!(second.created_files.is_empty());
        assert_eq!(second.existing_files_preserved.len(), 9);
        assert_eq!(
            fs::read_to_string(root.join("index.md")).expect("read preserved index.md"),
            custom_index
        );
    }
}
