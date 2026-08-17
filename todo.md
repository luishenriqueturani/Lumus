# Lumus — TODO

Fonte local das tarefas do quadro Task Hive. Cada item abaixo é um card; ao concluir no código, marcar o checkbox **e** mover/concluir a tarefa no quadro.

| Campo | Valor |
|---|---|
| Projeto | [Lumus](http://orangepi.local:8080/projects) |
| ID | `739533154041335808` |
| Colunas | A Fazer (`744550540020682752`) → Em Progresso (`744550540301701120`) → Concluído (`744550540536582144`) · Futuro (`744550540796628992`) |
| Última sincronização | 2026-08-17 15:29 |

**Fluxo:** implementar → marcar aqui → `PATCH` stage / `POST .../completions` no Task Hive. Não deixar este arquivo e o quadro divergirem.

---

## Visão

Assistente de estudos **local** (Tauri + React/TS): captura a tela sob demanda, manda a imagem a um modelo de visão no PC e devolve um insight. Sem coleta passiva. Alvo: **Linux desktop** (KDE Plasma e GNOME), não uma distro só.

## Decisões

Detalhe e justificativa: [`README.md`](./README.md). Resumo:

| Tema | Decisão |
|---|---|
| Desktop | Plasma **e** GNOME, via **XDG Desktop Portal** (tema + screenshot). Sem Adwaita obrigatório, sem `grim` como único caminho. |
| Distro | Linux genérico. **CachyOS + Plasma** é o ambiente de dev atual (Arch). |
| Pacote MVP | **AppImage** (target nativo do Tauri, um arquivo, várias distros). |
| Pacote desktop | **Flatpak** em seguida (sandbox, Flathub, portais no sandbox). `.deb`/`.rpm` são extra. |
| Runtime IA | **Ollama** no default. Ele **já faz visão** (não é só texto). |
| Modelo visão | **qwen2.5vl:7b** (OCR/UI/código na tela). LLaVA fica legado. |
| Integração | Client **OpenAI-compatible** (`/v1/chat/completions`) para poder apontar a llama.cpp/LM Studio depois. |

### Por que Ollama basta no MVP

O killer feature do MVP é screenshot → texto. Ollama aceita imagem na API e tem modelos VL de primeira linha (`qwen2.5vl`, `llama3.2-vision`, `minicpm-v`, `gemma3`). llama.cpp é o motor por baixo (fallback avançado). vLLM é servidor multi-usuário — fora de escopo.

**Conversa por voz** (pós-MVP) não vem de graça no Ollama: ele não tem STT nem TTS nativos. O caminho realista é um pipeline em volta do mesmo Ollama: microfone → VAD (Silero) → faster-whisper → modelo de chat 3B–8B → Piper ou Kokoro. GPU deixa a latência em ~1–2s; só CPU fica em ~5–10s. Speech-to-speech de verdade (Moshi) é outro stack, mais pesado.

## Status

- Fase 1.1 (ambiente) concluída
- Pesquisa de runtimes de IA concluída (Ollama + visão)
- Pesquisa de conversa por voz concluída (pipeline Whisper + Ollama + TTS; pós-MVP)
- Fase 1.2 (overlay, tray, tema XDG, hotkeys) concluída
- Fase 1.3 (client OpenAI-compatível + ping/geração) concluída
- Fase 2.1 (captura via portal XDG + fallback CLI + Base64) concluída
- Fase 2.2 (atalho global de captura, personalizável) concluída
- Fase 3.1 (visão qwen2.5vl:7b, streaming e templates) concluída
- Fase 3.2 (progresso com cancelar, copiar resultado, notificações) concluída
- Fase 3.3 (configurações, modelos, persistência) concluída
- Próximo: Fase 4 — testes, docs e distribuição

---

## MVP

### Fase 1.1 — Configuração do ambiente

- [x] Inicializar projeto Tauri (Rust + React/TS + Vite) — `744550542663094272`
- [x] Configurar ambiente de desenvolvimento (CachyOS) — `744550543732641792`
- [x] Criar estrutura básica de diretórios do projeto — `744550544735080448`
- [x] Avaliar runtimes de IA local (Ollama atende visão) — `744554496293736448`
- [x] Avaliar conversa por voz local (pipeline, não nativo no Ollama) — `744557170116399104`

### Fase 1.2 — Interface básica (Plasma e GNOME)

- [x] Janela flutuante principal com campo de input — `744550545750102016`
- [x] Configurar janela como overlay always-on-top — `744550546437967872`
- [x] Seguir o tema do sistema (GNOME e KDE via XDG portal) — `744550547155193856`
- [x] Ícone na system tray com menu abrir/fechar — `744550547922751488`
- [x] Atalho global Ctrl+Alt+L para abrir/fechar a janela — `744550548610617344`
- [x] Suporte à tecla Copilot para abrir o Lumus — `744550549285900288`

### Fase 1.3 — Runtime de IA

- [x] Cliente LLM OpenAI-compatível (Ollama agora, llama.cpp depois) — `744554494439854080`
- [x] Ping do runtime local (Ollama) e status na UI — `744550549965377536`
- [x] Geração de texto via API OpenAI-compatível (Ollama) — `744550550665826304`
- [x] Tratamento de erros e timeouts do runtime local — `744550551362080768`

### Fase 2.1 — Captura de tela (portal, não CLI de uma DE)

- [x] Captura de tela via XDG Desktop Portal (GNOME e KDE) — `744550552058335232`
- [x] Implementar captura no Rust (portal + fallback CLI) — `744550552762978304`
- [x] Codificar screenshot em Base64 e expor comando Tauri — `744550553517953024`

### Fase 2.2 — Atalho global

- [x] Registrar hotkey global e ligar à captura de tela — `744550554218401792`
- [x] Permitir personalizar o atalho e tratar conflitos — `744550554910461952`

### Fase 3.1 — Análise multimodal

- [x] Configurar modelo de visão no Ollama (qwen2.5vl:7b) — `744550555636076544`
- [x] Enviar imagem Base64 + prompt (visão) com streaming — `744550556344913920`
- [x] Templates de prompts para estudo — `744550557045362688`

### Fase 3.2 — UX

- [x] Overlay de progresso com cancelamento — `744550557762588672`
- [x] Painel de resultado com copiar e nova análise — `744550558467231744`
- [x] Notificações de sistema (sucesso e erro) — `744550559180263424`

### Fase 3.3 — Preferências

- [x] Tela de configurações (runtime, atalhos, notificações, API cloud) — `744550559884906496`
- [x] Gerenciar modelos nas configurações (baixar, remover, definir o ativo; sugerir qwen2.5vl:7b) — `744576487075745792`
- [x] Persistir preferências localmente — `744550560581160960`

### Fase 4 — Testes, docs e distribuição

- [ ] Testes em Linux (Plasma, GNOME, Wayland; não só CachyOS) — `744550561281609728`
- [ ] Documentar instalação multi-distro, uso e troubleshooting — `744550562091110400`
- [ ] Build AppImage (empacotamento Linux do MVP) — `744550562921582592`
- [ ] Build Flatpak (sandbox, Flathub e portais XDG) — `744554495521984512`

---

## Futuro (pós-MVP)

Coluna Task Hive **Futuro**. Não entram no fluxo A Fazer → Em Progresso → Concluído até serem promovidas.

- [ ] Detecção automática de contexto na tela — `744550563613642752`
- [ ] Modo Assistir Aula (captura periódica + resumos) — `744550564284731392`
- [ ] OCR (Tesseract) e análise de diagramas — `744550564964208640`
- [ ] Histórico SQLite, tags e busca semântica — `744550565635297280`
- [ ] Exportação (PDF/Markdown) e Obsidian/Notion — `744550566318968832`
- [ ] Flashcards, Pomodoro e estatísticas de estudo — `744550566990057472`
- [ ] Modo foco (bloquear distrações) — `744550567686311936`
- [ ] Transcrição e resumo de aulas em áudio (Whisper local) — `744550568357400576`
- [ ] Conversa por voz local (mic → Whisper → Ollama → TTS) — `744557171219501056`
- [ ] Análise de PDFs e clipboard inteligente — `744550569087209472`
- [ ] Captura de região da tela (não tela inteira) — `744550569837989888`
- [ ] Sync privado, prompts comunitários e colaboração — `744550570517467136`
- [ ] Performance (cache, compressão, GPU, background) — `744550571205332992`
- [ ] Plugins, API local e múltiplos LLMs — `744550571922558976`
- [ ] Suporte multiplataforma (Windows, macOS; Linux já via AppImage/Flatpak) — `744550572618813440`
- [ ] Privacidade avançada (criptografia, incógnito, audit) — `744550573336039424`
- [ ] UI avançada (temas, layouts, modo apresentação) — `744550574049071104`
- [ ] Acessibilidade (screen reader, contraste, fonte) — `744550574871154688`
- [ ] Ferramentas educacionais (quiz, SRS, mapas mentais) — `744550575659683840`
- [ ] Integrações acadêmicas (ABNT/APA, Zotero, LaTeX) — `744550576569847808`

---

## Metas do MVP

- Tempo de resposta < 3s para análise de texto
- Tempo de resposta < 10s para análise de imagem (`qwen2.5vl:7b`)
- Taxa de sucesso de captura de tela > 95% (portal no Plasma e no GNOME)
- Tema claro/escuro correto nos dois desktops
- Zero coleta de dados externos
- Um AppImage instalável fora da máquina de build

## Dependências (dev)

O app empacotado não deve exigir CachyOS. No desenvolvimento (CachyOS / Arch):

```bash
# Rust
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh

# Tauri (CachyOS / Arch)
sudo pacman -S --needed webkit2gtk-4.1 base-devel openssl appmenu-gtk-module libappindicator-gtk3 librsvg xdg-desktop-portal xdg-desktop-portal-kde

# Bun
curl -fsSL https://bun.sh/install | bash

# Ollama (qualquer distro)
curl -fsSL https://ollama.com/install.sh | sh
ollama pull qwen2.5vl:7b

# Portais (já vêm no Plasma e no GNOME)
# xdg-desktop-portal + xdg-desktop-portal-kde  ou  xdg-desktop-portal-gnome
```

Fallback de screenshot só se o portal falhar: `grim`+`slurp` (wlroots), `spectacle` (Plasma), `gnome-screenshot`.

## Estrutura de código sugerida

```
src-tauri/src/
├── main.rs
├── lib.rs
├── catalog.rs           # SQLite: modelos instalados + visão (Ollama /api/show)
├── prefs.rs             # settings.json (runtime, cloud, notificações, modelo ativo)
├── commands/
│   ├── mod.rs
│   ├── llm/             # client OpenAI-compatível (chat, modelos, HTTP)
│   ├── screenshot.rs    # ashpd portal + fallback CLI
│   └── settings.rs      # preferências, pull/delete de modelos
├── hotkey.rs
└── utils/
    ├── mod.rs
    ├── theme.rs         # XDG color-scheme
    └── system.rs

src/
├── components/
│   └── Settings.tsx
├── prompts.ts           # templates de estudo
├── hooks/
│   ├── useLlm.ts
│   ├── useScreenshot.ts
│   ├── useHotkey.ts
│   └── useSettings.ts
├── services/
│   └── tauri.ts
└── styles/
    └── theme.ts         # prefers-color-scheme, sem Adwaita hardcoded
```
