# CleanUp AI Lab 0.1.0

Laboratório independente do CleanUp 3.3.1. Execute em uma pasta gravável. Só os caminhos virtuais gerados em memória entram na classificação. O laboratório não varre diretórios nem executa ações sobre os itens. Os pesos ficam fora do Git.

## Windows 10/11 x64

Extraia o ZIP inteiro. Abra CleanUp-AI-Lab.exe e use **Executar regras Rust** para testar sem modelos. Cole um ou dois caminhos absolutos de arquivos GGUF nos campos correspondentes. Escolha CPU, CUDA 12.4 (driver NVIDIA compatível) ou Vulkan (driver Vulkan instalado). Clique em **Comparar modelos**. Comece com 1 caso para verificar a inferência, depois 30 e 600. Cada modelo é carregado separadamente. Use CPU se a memória de vídeo for insuficiente. Somente o primeiro dispositivo do backend é usado. A execução GPU exige confirmação de camadas transferidas pelo servidor.

### Pesos aceitos

Baixe manualmente estas versões Q4_K_M. A importação é por referência e valida GGUF v3, tamanho e SHA-256 antes de iniciar o servidor. Uma nova conversão requer revisão dos hashes.

* [Qwen3.5 2B da Unsloth](https://huggingface.co/unsloth/Qwen3.5-2B-GGUF/resolve/main/Qwen3.5-2B-Q4_K_M.gguf) — 1280835840 bytes, `aaf42c8b7c3cab2bf3d69c355048d4a0ee9973d48f16c731c0520ee914699223`
* [SmolLM3 3B do ggml-org](https://huggingface.co/ggml-org/SmolLM3-3B-GGUF/resolve/main/SmolLM3-Q4_K_M.gguf) — 1915305312 bytes, `8334b850b7bd46238c16b0c550df2138f0889bf433809008cc17a8b05761863e`

## Método

15 cenários × 40 variações determinísticas. O gabarito prioriza preservar links, arquivos em uso e conteúdo pessoal ou de sistema. Cache representa material regenerável com idade mínima de sete dias. Ambiguidades exigem revisão. O classificador Rust usa diretórios e extensões. O gabarito de cada cenário foi definido separadamente e não entra no prompt. As variações são correlacionadas. Estes dados não estimam segurança ou precisão em arquivos reais.

O servidor local llama.cpp b13805 usa loopback, modo offline, 4 threads, contexto 2048, temperatura zero, semente 42 e gramática de três rótulos. A previsão bruta é pontuada antes da verificação. Respostas inválidas contam como erro e vão para revisão. A verificação força preservação para links ou itens ativos e rebaixa sugestões Cache sem confirmação pelas regras. Acurácia é a fração de acertos. Precisão Cache é a fração correta entre as previsões Cache. Sem previsões Cache o valor é indisponível.

A duração média por passagem inclui classificação, verificação e construção das linhas, inclusive HTTP local para IA. Exclui hash, inicialização, aquecimento e exportação. Rust repete a mesma série por pelo menos 600 ms para permitir amostragem. A IA faz uma passagem. RAM é o pico amostrado da soma das memórias residentes dos processos do laboratório e servidor. CPU é a soma percentual com 100% por núcleo. Amostras a cada 250 ms aproximadamente. GPU e VRAM são picos globais via nvidia-smi no dispositivo NVIDIA 0 a cada segundo, que pode diferir da GPU Vulkan selecionada. Sem telemetria disponível aparece N/D. Picos breves podem escapar.

Relatórios por execução em `reports/<instante>/results.{html,json,csv}` no diretório corrente. Em caso de erro a interface salva as séries completas e informa a interrupção. Não confunda o resultado Rust com inferência.

## Desenvolvimento

Dentro de lab, use Rust 1.101.0. Em Linux instale os binários oficiais do llama.cpp b13805 no PATH. No Windows use a pasta runtime do pacote ao lado do executável.

```sh
cargo test --locked
cargo run --locked -- dataset
cargo run --locked -- rules
cargo run --locked -- verify /caminho/modelo.gguf
cargo run --locked -- compare /caminho/modelo.gguf CPU 30
cargo run --locked
cargo build --locked --release --target x86_64-pc-windows-gnu
python3 portable.py target/x86_64-pc-windows-gnu/release/cleanup-ai-lab.exe target/packages CleanUp-AI-Lab.zip
```

O empacotador requer Python 3.11+, baixa os pacotes oficiais, valida SHA-256 e testa CRC. Use um novo nome para cada ZIP. Observe as licenças do [llama.cpp](https://github.com/ggml-org/llama.cpp/releases/tag/b13805), dos runtimes NVIDIA e dos modelos antes de redistribuir.
