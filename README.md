# Lumus — assistente de estudos local

Assistente pessoal rápido e focado em **privacidade**: a IA roda na máquina do usuário, analisa o contexto (principalmente a tela) só quando pedido, e não coleta dados passivamente.

## Objetivos

1. **IA local:** runtime no próprio PC (Ollama por padrão). Modelos de visão analisam screenshots sem enviar a imagem para a nuvem.
2. **App nativo Linux:** Tauri (Rust + React/TS), leve, com hotkey global, tray e overlay. Alvo: desktop Linux (KDE Plasma **e** GNOME), não uma distro só.
3. **Killer feature:** atalho global captura a tela, manda a imagem ao modelo de visão e devolve um insight ou uma ação.
4. **Flexibilidade:** API cloud opcional (Gemini etc.) só se o modelo local não der conta. O client HTTP fala OpenAI-compatible, então dá para apontar para llama.cpp/LM Studio depois.

## Stack

| Componente | Tecnologia | Por quê |
| :--- | :--- | :--- |
| App | **Tauri 2** (Rust + React/TS + Vite) | Leve, nativo, permissões explícitas. |
| Backend | **Rust** | Screenshot, hotkey, HTTP, tray. |
| UI | **React / TypeScript** | Overlay rápido; tema via `prefers-color-scheme`. |
| Tema / captura | **XDG Desktop Portal** | Mesmo caminho no Plasma e no GNOME (e dentro de Flatpak). |
| Runtime LLM | **Ollama** (default) | Instala fácil, REST + `/v1/chat/completions`, visão nativa. |
| Modelos | **qwen2.5vl:7b** (default de visão) | OCR, UI, gráficos e código na tela; melhor que LLaVA para estudo. |
| Empacotamento | **AppImage** (MVP) + **Flatpak** (loja/desktop) | Multi-distro; Tauri gera AppImage nativo. |
| Alvo | **Linux desktop** (Wayland: Plasma e GNOME) | CachyOS + Plasma é o ambiente de dev atual. |

## Decisões (ago/2026)

### Tema: GNOME **e** KDE Plasma

Não amarrar a Adwaita. Claro/escuro vem de `org.freedesktop.appearance.color-scheme` (portal XDG), que o Plasma e o GNOME implementam. A UI escuta `prefers-color-scheme` e o evento de tema do Tauri.

Captura de tela pelo **Screenshot portal** (`ashpd`), não por `grim`/`spectacle` como único caminho. CLIs ficam de fallback.

### Empacotamento: AppImage no MVP, Flatpak em seguida

| Formato | Papel | Notas |
| :--- | :--- | :--- |
| **AppImage** | Entrega do MVP | Target nativo do `tauri build`; um arquivo, várias distros; precisa FUSE; build em Ubuntu 22.04/Debian 12 por causa do glibc. |
| **Flatpak** | Distribuição “de verdade” | Melhor sandbox, atualização, Flathub; portais de screenshot/tema funcionam no sandbox. Não é target nativo do Tauri — manifesto a partir do `.deb`. |
| .deb / .rpm | Extra | O Tauri já gera; úteis, mas não substituem um formato universal. |

Não empacotar só para CachyOS. O teste mínimo é Plasma **e** GNOME em pelo menos uma distro além da de desenvolvimento.

### IA local: Ollama atende o projeto

Ollama **não** é só texto. A API aceita imagens (`images[]` / chat com `image_url`) e há modelos de visão de primeira linha.

| Runtime | Papel no Lumus |
| :--- | :--- |
| **Ollama** | Default. `ollama pull` + serviço em `:11434`. Visão nativa. |
| **llama.cpp** (`llama-server`) | Fallback avançado (mesmo motor por baixo do Ollama). Mais controle, mais operação. |
| **LM Studio** | GUI para o usuário; o app pode apontar para o server OpenAI-compatível. |
| **LocalAI** | Depois, se quisermos Whisper/TTS/imagem no mesmo daemon. |
| **vLLM** | Servidor multi-usuário. Fora de escopo. |

Default de visão: **qwen2.5vl:7b** (tela, OCR, diagramas). Alternativas: `llama3.2-vision:11b`, `minicpm-v`, `moondream` (PC fraco). LLaVA fica como legado.

O código fala **OpenAI-compatible** (`/v1/chat/completions`), não só `/api/generate` do Ollama, para trocar de runtime sem reescrever o app.

Conversa por voz (falar no mic e ouvir a resposta) **não** é nativa no Ollama. No pós-MVP vira um pipeline em volta do mesmo runtime: faster-whisper + modelo de chat 3B–8B + Piper/Kokoro. Isso não muda o MVP.

### Conversa por voz (pós-MVP)

Ollama continua o cérebro. Ele não transcreve nem sintetiza fala (issues abertas; sem STT/TTS no roadmap atual). Stack realista:

1. VAD (Silero) detecta o fim da fala
2. **faster-whisper** transcreve
3. **Ollama** gera a resposta em streaming (modelo pequeno de chat, não o VL da tela)
4. **Piper** ou **Kokoro** falam frase a frase enquanto o texto ainda está saindo

| Hardware | Latência percebida |
| :--- | :--- |
| GPU ~RTX 3060 12 GB | ~1–2 s até a primeira palavra |
| CPU moderno, 16 GB RAM | ~5–10 s (usável, não “ao vivo”) |
| Speech-to-speech (Moshi) | ~200 ms, outro stack, menos flexível |

Mínimo razoável: 16 GB RAM; GPU 8 GB+ se a conversa tiver que parecer natural.

Tarefas detalhadas: [`todo.md`](./todo.md) (espelho do [Task Hive](http://orangepi.local:8080/projects)).

## Roadmap

### Fase 1 — MVP de UI e runtime

- [x] Projeto Tauri (Rust + React/TS) e toolchain.
- [x] Overlay flutuante, tray, hotkey (`Ctrl+Alt+L` / tecla Copilot).
- [x] Tema do sistema via portal XDG (Plasma e GNOME).
- [x] Client OpenAI-compatível + ping/geração no Ollama.

### Fase 2 — Tela e hotkey

- [x] Screenshot pelo portal XDG (fallback CLI).
- [x] Hotkey global dispara a captura.

### Fase 3 — Visão e UX

- [x] Modelo de visão (`qwen2.5vl:7b`) + streaming.
- [x] Overlay de progresso, copiar resultado e notificações.
- [x] Tela de configurações, gestão de modelos e persistência.

### Fase 4 — Qualidade e distribuição

- [ ] Testes em Plasma e GNOME (não só CachyOS).
- [ ] AppImage do MVP; Flatpak em seguida.
- [ ] README de instalação multi-distro.

## IDE

[VS Code](https://code.visualstudio.com/) / Cursor + [Tauri](https://marketplace.visualstudio.com/items?itemName=tauri-apps.tauri-vscode) + [rust-analyzer](https://marketplace.visualstudio.com/items?itemName=rust-lang.rust-analyzer).
