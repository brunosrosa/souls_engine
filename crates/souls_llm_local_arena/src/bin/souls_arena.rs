//! # souls_arena (CLI Standalone Executable)
//!
//! Bare-metal profiling and evaluation CLI for local models on Windows 11.
//! Usage:
//!   souls_arena list [--tier <0|0.5|1|2|3|4>]
//!   souls_arena sync
//!   souls_arena run [--type <1|2|3|4|5|all>] [--model <name>] [--tier <tier>] [--engine <engine>] [--output <path>]

use std::env;
use std::process::ExitCode;
use souls_llm_local_arena::{
    are_speculative_family_compatible, default_model_directories, export_markdown_dossier,
    is_hidden_state_drafter_arch, print_cognitive_eval_table, print_hardware_profile_table,
    print_model_list_table, print_pressure_table, print_speculative_table, print_vision_table,
    resolve_dynamic_speculative_plan, resolve_vault_db_path, scan_local_models, ArenaRunner,
    BenchmarkType, EngineType, ModelTier, VaultManager,
};

#[tokio::main]
async fn main() -> ExitCode {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        print_usage();
        return ExitCode::SUCCESS;
    }

    // Check for direct gigatoken benchmark invocation
    // e.g., `souls_arena --test gigatoken`, `souls_arena test gigatoken`, or `souls_arena gigatoken`
    if args.iter().any(|a| a == "gigatoken") {
        #[cfg(feature = "gigatoken_bench")]
        {
            return handle_gigatoken(&args[1..]).await;
        }
        #[cfg(not(feature = "gigatoken_bench"))]
        {
            eprintln!("[!] O benchmark Gigatoken requer a feature flag '--features gigatoken_bench'.");
            eprintln!("    Execute: cargo run -p souls_llm_local_arena --bin souls_arena --features gigatoken_bench -- --test gigatoken");
            return ExitCode::from(1);
        }
    }

    match args[1].to_lowercase().as_str() {
        "list" | "ls" => handle_list(&args[2..]),
        "sync" => handle_sync().await,
        "run" | "bench" | "test" => handle_run(&args[2..]).await,
        "help" | "--help" | "-h" => {
            print_usage();
            ExitCode::SUCCESS
        }
        _ => {
            eprintln!("[!] Comando desconhecido: '{}'. Use 'souls_arena help'.", args[1]);
            ExitCode::from(1)
        }
    }
}

fn print_usage() {
    println!("\n=========================================================================================================");
    println!("  🏟️ SOULS ARENA — CLI STANDALONE DE BENCHMARK & SILÍCIO LOCAL");
    println!("=========================================================================================================");
    println!("  Uso:");
    println!("    souls_arena list [--tier <0|0.5|1|2|3|4>]");
    println!("        Lista todos os modelos detectados no disco (LMStudio e .souls_data).");
    println!();
    println!("    souls_arena sync");
    println!("        Sincroniza os modelos descobertos no SQLite 'souls_heuristic_vault.db'.");
    println!();
    println!("    souls_arena --test gigatoken [--model <id>] [--bytes <n>] [--iterations <n>] [--pad-token <id>] [--file <caminho>]");
    println!("        Executa o benchmark empírico comparativo A/B do Gigatoken (Zero-Copy Mmap + 64-token alignment).");
    println!();
    println!("    souls_arena run [--type <1|2|3|4|5|all>] [--model <nome>] [--tier <0|0.5|1|2|3|4>] [--engine <engine>] [--output <caminho>]");
    println!("        Executa a bateria de benchmark selecionada.");
    println!();
    println!("  Parâmetros do 'run':");
    println!("    --type <1..5|all>  Tipo de bateria (1: HardwareProfile, 2: CognitiveEval, 3: Vision, 4: Speculative, 5: Pressure, all)");
    println!("    --model <filtro>   Nome ou substring do modelo a testar");
    println!("    --tier <0..4>      Filtra modelos pelo ModelTier");
    println!("    --engine <motor>   Motor: llama-cuda, llama-vulkan, llama-cpu, onnx-cpu, mock (default: auto pelo hardware)");
    println!("    --reps <N>         Número de amostras no Type 1 para mediana (default: 6)");
    println!("    --output <arquivo> Caminho para exportar o dossiê Markdown em docs/telemetry/reports/");
    println!("=========================================================================================================\n");
}

fn handle_list(args: &[String]) -> ExitCode {
    let tier_filter = parse_flag_value(args, "--tier").and_then(|t| ModelTier::parse(&t));
    let dirs = default_model_directories();
    let mut models = scan_local_models(&dirs);

    if let Some(target_tier) = tier_filter {
        models.retain(|m| m.tier == target_tier);
    }

    print_model_list_table(&models);
    ExitCode::SUCCESS
}

async fn handle_sync() -> ExitCode {
    println!("[*] Iniciando varredura e sincronização com o Heuristic Vault...");
    let runner = ArenaRunner::new();
    match runner.sync_models_to_vault().await {
        Ok(count) => {
            println!("[✓] Sucesso: {} modelos sincronizados no banco SQLite.", count);
            println!("[*] Sincronizando HardLinks com a pasta do Hermes Agent (%LOCALAPPDATA%\\hermes\\models)...");
            match runner.sync_hermes_links(None) {
                Ok(report) => {
                    println!(
                        "[✓] Hermes Links sincronizados: {} criados, {} verificados, {} obsoletos removidos.",
                        report.links_created, report.links_verified, report.links_removed
                    );
                }
                Err(e) => {
                    eprintln!("[!] Aviso: Falha ao sincronizar links do Hermes: {}", e);
                }
            }
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("[!] Erro ao sincronizar vault: {}", err);
            ExitCode::from(1)
        }
    }
}

async fn handle_run(args: &[String]) -> ExitCode {
    let bench_type_str = parse_flag_value(args, "--type").unwrap_or_else(|| "1".to_string());
    let bench_type = match BenchmarkType::parse(&bench_type_str) {
        Some(bt) => bt,
        None => {
            eprintln!("[!] Tipo de benchmark inválido: '{}'. Opções: 1, 2, 3, 4, 5, all.", bench_type_str);
            return ExitCode::from(1);
        }
    };

    let model_filter = parse_flag_value(args, "--model");
    let tier_filter = parse_flag_value(args, "--tier").and_then(|t| ModelTier::parse(&t));
    let engine_type = if let Some(e) = parse_flag_value(args, "--engine") {
        EngineType::parse(&e).unwrap_or(EngineType::LlamaCppCuda)
    } else {
        match tier_filter {
            Some(ModelTier::Tier0Bootstrap) | Some(ModelTier::Tier05Epistemic) => EngineType::LlamaCppCpu,
            _ => {
                let gpus = souls_inference_runtime::enumerate_gpu_adapters();
                let (_, avail_ram) = souls_inference_runtime::query_system_ram_mb();
                let policy = souls_inference_runtime::classify_hardware_tier(
                    &gpus,
                    avail_ram,
                    true,
                    32 * 1024 * 1024 * 1024,
                );
                match policy.recommended_backend {
                    souls_protocol::ComputeBackend::Cuda => EngineType::LlamaCppCuda,
                    souls_protocol::ComputeBackend::Vulkan => EngineType::LlamaCppVulkan,
                    _ => EngineType::LlamaCppCpu,
                }
            }
        }
    };
    let output_file = parse_flag_value(args, "--output");
    let reps_override = parse_flag_value(args, "--reps")
        .and_then(|s| s.trim().parse::<usize>().ok())
        .filter(|&n| n >= 1);

    let dirs = default_model_directories();
    let all_models = scan_local_models(&dirs);
    let mut models = all_models.clone();

    // Apply filters
    if let Some(ref pattern) = model_filter {
        let pat_lower = pattern.to_lowercase();
        models.retain(|m| m.model_id.to_lowercase().contains(&pat_lower) || m.file_path.to_string_lossy().to_lowercase().contains(&pat_lower));
    }
    if let Some(target_tier) = tier_filter {
        models.retain(|m| m.tier == target_tier);
    }

    if models.is_empty() {
        eprintln!("[!] Nenhum modelo encontrado com os filtros. Abortando para nao persistir placar sintético.");
        return ExitCode::FAILURE;
    }

    println!("\n[*] Executando {} em {} modelo(s) usando motor '{}'...",
        bench_type.as_str(), models.len(), engine_type.as_str()
    );

    let vault_path = resolve_vault_db_path();
    let vault = match VaultManager::connect(&vault_path).await {
        Ok(v) => {
            println!("[*] Conectado ao Heuristic Vault SQLite em: {:?}", vault_path);
            Some(v)
        }
        Err(e) => {
            eprintln!("[!] AVISO: Falha ao conectar ao Heuristic Vault SQLite ({:?}): {}", vault_path, e);
            None
        }
    };

    let mut runner = ArenaRunner::new();
    let mut hw_results = Vec::new();
    let mut cog_results = Vec::new();
    let mut vision_results = Vec::new();
    let mut spec_results = Vec::new();
    let mut pressure_results = Vec::new();
    // Acumula falhas de bateria para NAO retornar ExitCode::SUCCESS quando
    // uma medicao for abortada (ex.: ThermalThrottled pelo NVML watchdog).
    let mut battery_failures = 0usize;

    for m in &models {
        println!(" -> Processando: {} [{}]", m.model_id, m.tier.as_str());

        if bench_type == BenchmarkType::Type1Hardware || bench_type == BenchmarkType::All {
            let t1_res = if let Some(reps) = reps_override {
                runner.run_hardware_profile_with_reps(m, engine_type, reps).await
            } else {
                runner.run_hardware_profile(m, engine_type).await
            };
            match t1_res {
                Ok(res) => {
                    if let Some(ref v) = vault {
                        if let Err(ve) = v.record_hardware_profile(&res).await {
                            eprintln!("    [!] Erro ao persistir telemetria no vault para {}: {}", m.model_id, ve);
                        } else {
                            println!("    [✓] Telemetria registrada com sucesso no vault.");
                        }
                    }
                    hw_results.push(res);
                }
                Err(e) => eprintln!("    [!] Erro no Type 1 para {}: {}", m.model_id, e),
            }
        }

        if bench_type == BenchmarkType::Type2Cognitive || bench_type == BenchmarkType::All {
            match runner.run_cognitive_eval(m, engine_type, "ast").await {
                Ok(res) => {
                    if let Some(ref v) = vault {
                        if let Err(ve) = v.record_cognitive_eval(&res).await {
                            eprintln!("    [!] Erro ao registrar Type 2 (AST) no vault: {}", ve);
                        }
                    }
                    cog_results.push(res);
                }
                Err(e) => eprintln!("    [!] Erro no Type 2 (AST) para {}: {}", m.model_id, e),
            }
            match runner.run_cognitive_eval(m, engine_type, "json").await {
                Ok(res) => {
                    if let Some(ref v) = vault {
                        if let Err(ve) = v.record_cognitive_eval(&res).await {
                            eprintln!("    [!] Erro ao registrar Type 2 (JSON) no vault: {}", ve);
                        }
                    }
                    cog_results.push(res);
                }
                Err(e) => eprintln!("    [!] Erro no Type 2 (JSON) para {}: {}", m.model_id, e),
            }
            match runner.run_cognitive_eval(m, engine_type, "cot").await {
                Ok(res) => {
                    if let Some(ref v) = vault {
                        if let Err(ve) = v.record_cognitive_eval(&res).await {
                            eprintln!("    [!] Erro ao registrar Type 2 (CoT) no vault: {}", ve);
                        }
                    }
                    cog_results.push(res);
                }
                Err(e) => eprintln!("    [!] Erro no Type 2 (CoT) para {}: {}", m.model_id, e),
            }
            match runner.run_cognitive_eval(m, engine_type, "hard").await {
                Ok(res) => {
                    if let Some(ref v) = vault {
                        if let Err(ve) = v.record_cognitive_eval(&res).await {
                            eprintln!("    [!] Erro ao registrar Type 2 (Hard Eval) no vault: {}", ve);
                        } else {
                            println!("    [✓] Telemetria Type 2 (HardEval Discriminatório: {:.1}%) registrada no vault.", res.accuracy_pct);
                        }
                    }
                    cog_results.push(res);
                }
                Err(e) => eprintln!("    [!] Erro no Type 2 (Hard Eval) para {}: {}", m.model_id, e),
            }
        }

        if bench_type == BenchmarkType::Type3Vision || bench_type == BenchmarkType::All {
            match runner.run_multimodal_vision(m, engine_type).await {
                Ok(v_res) => {
                    if let Some(ref v) = vault {
                        if let Err(ve) = v.record_multimodal_vision(&v_res).await {
                            eprintln!("    [!] Erro ao registrar Type 3 no vault: {}", ve);
                        } else {
                            println!("    [✓] Telemetria Type 3 (MultimodalVision) registrada no vault.");
                        }
                    }
                    vision_results.push(v_res);
                }
                Err(e) => eprintln!("    [!] Erro no Type 3 para {}: {}", m.model_id, e),
            }
        }

        if bench_type == BenchmarkType::Type4Speculative || bench_type == BenchmarkType::All {
            let (target_model, drafter_cand) = if m.tier == ModelTier::Tier4Drafter
                || is_hidden_state_drafter_arch(m.architecture.as_deref())
                || m.manifest_drafter_for.is_some()
            {
                let target_cand = all_models.iter().find(|cand| {
                    cand.tier != ModelTier::Tier4Drafter && are_speculative_family_compatible(cand, m)
                });
                (target_cand.unwrap_or(m), target_cand.map(|_| m))
            } else {
                let plan = resolve_dynamic_speculative_plan(m, &all_models);
                let drafter_cand = if plan.status == "PairedAvailable" {
                    plan.companion_id
                        .as_deref()
                        .and_then(|cid| all_models.iter().find(|cand| cand.model_id == cid))
                } else {
                    None
                };
                (m, drafter_cand)
            };
            match runner.run_speculative_draft(target_model, engine_type, drafter_cand).await {
                Ok(s_res) => {
                    if let Some(ref v) = vault {
                        if let Err(ve) = v.record_speculative_draft(&s_res).await {
                            eprintln!("    [!] Erro ao registrar Type 4 no vault: {}", ve);
                        } else {
                            println!("    [✓] Telemetria Type 4 (SpeculativeDraft) registrada no vault.");
                        }
                    }
                    spec_results.push(s_res);
                }
                Err(e) => eprintln!("    [!] Erro no Type 4 para {}: {}", m.model_id, e),
            }
        }

        if bench_type == BenchmarkType::Type5Pressure || bench_type == BenchmarkType::All {
            match runner.run_context_pressure(m, engine_type).await {
                Ok(p_res) => {
                    if let Some(ref v) = vault {
                        if let Err(ve) = v.record_context_pressure(&p_res).await {
                            eprintln!("    [!] Erro ao registrar Type 5 no vault: {}", ve);
                        } else {
                            println!("    [✓] Telemetria Type 5 (ContextPressure) registrada com sucesso no vault.");
                        }
                    }
                    pressure_results.push(p_res);
                }
                Err(e) => {
                    eprintln!("    [!] Erro no Type 5 para {}: {}", m.model_id, e);
                    battery_failures += 1;
                }
            }
        }
    }

    if !hw_results.is_empty() {
        print_hardware_profile_table(&hw_results);
    }
    if !cog_results.is_empty() {
        print_cognitive_eval_table(&cog_results);
    }
    if !vision_results.is_empty() {
        print_vision_table(&vision_results);
    }
    if !spec_results.is_empty() {
        print_speculative_table(&spec_results);
    }
    if !pressure_results.is_empty() {
        print_pressure_table(&pressure_results);
    }

    if let Some(dest) = output_file {
        match export_markdown_dossier(&dest, &hw_results, &cog_results) {
            Ok(_) => println!("[✓] Dossiê Markdown exportado com sucesso para: {}", dest),
            Err(e) => eprintln!("[!] Falha ao exportar dossiê Markdown: {}", e),
        }
    }

    if let Some(ref v) = vault {
        match v.recalculate_and_sync_task_profiles().await {
            Ok(n) => println!("[✓] {} perfis multi-dimensionais e Fronteira de Pareto recalculados e persistidos no vault SSOT.", n),
            Err(e) => eprintln!("[!] Falha ao recalcular perfis e Pareto no vault: {}", e),
        }
    }

    if battery_failures > 0 {
        eprintln!("[!] {} bateria(s) falharam — saindo com codigo de erro.", battery_failures);
        return ExitCode::from(1);
    }
    ExitCode::SUCCESS
}

fn parse_flag_value(args: &[String], flag: &str) -> Option<String> {
    for i in 0..args.len() {
        if args[i] == flag && i + 1 < args.len() {
            return Some(args[i + 1].clone());
        }
        if let Some(val) = args[i].strip_prefix(&format!("{}=", flag)) {
            return Some(val.to_string());
        }
    }
    None
}

#[cfg(feature = "gigatoken_bench")]
async fn handle_gigatoken(args: &[String]) -> ExitCode {
    use souls_llm_local_arena::gigatoken_bench::{
        print_gigatoken_report, run_gigatoken_ab_benchmark, GigatokenBenchmarkConfig,
    };
    use sqlx::sqlite::SqlitePoolOptions;

    let mut config = GigatokenBenchmarkConfig::default();

    if let Some(m) = parse_flag_value(args, "--model") {
        config.model_id = m;
    }
    if let Some(bytes_str) = parse_flag_value(args, "--bytes") {
        if let Ok(b) = bytes_str.parse::<usize>() {
            config.sample_text_bytes = b;
        }
    }
    if let Some(iter_str) = parse_flag_value(args, "--iterations") {
        if let Ok(it) = iter_str.parse::<usize>() {
            config.benchmark_iterations = it;
        }
    }
    if let Some(pad_str) = parse_flag_value(args, "--pad-token") {
        if let Ok(p) = pad_str.parse::<u32>() {
            config.custom_pad_token_id = Some(p);
        }
    }
    if let Some(file_str) = parse_flag_value(args, "--file") {
        config.custom_text_path = Some(std::path::PathBuf::from(file_str));
    }

    let vault_path = resolve_vault_db_path();
    let db_url = format!("sqlite://{}?mode=rwc", vault_path.to_string_lossy().replace('\\', "/"));
    let pool = SqlitePoolOptions::new()
        .max_connections(5)
        .connect(&db_url)
        .await
        .ok();

    match run_gigatoken_ab_benchmark(config, pool.as_ref()).await {
        Ok(report) => {
            print_gigatoken_report(&report);
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("[!] Erro durante execução do benchmark Gigatoken: {}", e);
            ExitCode::from(1)
        }
    }
}
