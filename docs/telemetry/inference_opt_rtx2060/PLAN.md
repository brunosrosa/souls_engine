# Plano Experimental Bracketed A/B (`inference-optimisation`)

## Objetivo
Qualificar objetivamente o runtime `llama.cpp` CUDA 12.4 em estado ocioso limpo (`< 60°C`, `< 15%` util GPU, notebook em energia AC, sem reprodução de vídeo) comparando:
- **Controle (`ctl`):** `b12144` (`0.9.0-dev`, commit `69ee2ecc0`, Clang `20.1.8`)
- **Candidato A (`cand_A`):** `b12969` (`1.1.0-dev`, commit `74e7f4465`, Clang `22.1.8`)
- **Candidato B (`cand_B`):** `b13269` (`1.1.1-dev`, commit `467be7e23`, Clang `22.1.8`)

## Protocolo e Critérios de Aceite
1. **Ordem Bracketed:** `ctl_1 -> cand_A -> ctl_2 -> cand_B -> ctl_3` (`-p 512 -n 128 -r 6 -ngl 99`, mediana de 6 repetições).
2. **Validade do Controle:** deriva `|ctl_after - ctl_before| / ctl_before <= 5,0%`.
3. **Porta de Regressão:** candidato só é qualificado se regressão for `<= 3,0%` em `tg128` (decode) E `<= 3,0%` em `pp512` (prefill) em ambos os modelos (`LFM3-1.7B-Q4_K_M` e `Hermes-3-Llama-3.2-3B-Q4_K_M`).
4. **Sonda Turing `sm_75`:** variar `-fa off`, `-fa on`, `-ub 1024` vs padrão (`-fa auto -ub 512`).
5. **Sonda de Compatibilidade de Novos Modelos (`b12969` e `b13269`):** testar suporte a `dspark-32K-Paretrix-Balanced`, `Aion-1.0-Instruct-2.3B-Q4_K_M` e `NVIDIA-Nemotron-Labs-Dory1.0-4B-Q5_K_M`.
