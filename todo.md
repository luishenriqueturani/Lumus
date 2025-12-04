# 📋 Lumus - Lista de Tarefas e Roadmap

## 📌 Sobre o Projeto

**Lumus** é um assistente pessoal inteligente focado em privacidade para estudos, utilizando IA local (Ollama) para análise contextual sob demanda.

**Stack Principal:** Tauri (Rust + React/TypeScript) + Ollama + Fedora 43

## 🔄 Status Atual do Projeto

**Última atualização:** Dezembro 2025

### ✅ Concluído
- ✅ **Fase 1.1 (Configuração do Ambiente)**: Projeto Tauri inicializado com sucesso
  - Rust toolchain configurado
  - React + TypeScript + Vite funcionando
  - Estrutura de diretórios criada
  - Dependências instaladas

### 🎯 Próximos Passos
- 🔄 **Fase 1.2**: Implementar interface básica (janela flutuante, tray, hotkeys)
- ⏳ **Fase 1.3**: Implementar comunicação com Ollama
- ⏳ **Fase 2**: Captura de tela e atalhos globais

---

## 🚀 Fase 1: Configuração e Prova de Conceito (MVP)

### 1.1 Configuração do Ambiente ✅
- [x] Inicializar projeto Tauri com template Rust + React/TypeScript
- [x] Configurar ambiente de desenvolvimento no Fedora 43
  - [x] Verificar Rust toolchain (rustc, cargo)
  - [x] Verificar Node.js e npm/pnpm
  - [x] Instalar dependências do Tauri
- [x] Configurar estrutura de diretórios do projeto

### 1.2 Interface Básica (Frontend)
- [ ] Criar janela flutuante principal
  - [ ] Implementar campo de input para interação
  - [ ] Configurar janela como flutuante/overlay
  - [ ] Adicionar suporte ao tema do sistema (Gnome)
- [ ] Implementar ícone na system tray
  - [ ] Adicionar menu de contexto na tray
  - [ ] Implementar ação de abrir/fechar pela tray
- [ ] Configurar atalhos de teclado para abrir a janela
  - [ ] Suporte para atalho personalizado (Ctrl + Alt + L)
  - [ ] Suporte para tecla Copilot (se disponível no hardware)
- [ ] Garantir integração visual com tema Gnome (light/dark mode)

### 1.3 Comunicação com Ollama
- [ ] Criar função assíncrona Rust (`#[tauri::command]`) para requisições HTTP
- [ ] Implementar função de "ping" para verificar status do Ollama
  - [ ] Verificar se o serviço está rodando (porta 11434)
  - [ ] Exibir status na UI
- [ ] Implementar função básica de geração de texto
  - [ ] Criar comando Tauri para enviar prompt ao Ollama
  - [ ] Expor função ao frontend
  - [ ] Testar comunicação bidirecional (Rust ↔ Frontend)
- [ ] Adicionar tratamento de erros e fallbacks

---

## 🔧 Fase 2: Integração de Recursos do OS

### 2.1 Captura de Tela (Screenshot)
- [ ] Pesquisar e escolher ferramenta CLI para screenshots no Fedora
  - [ ] Avaliar `grim` + `slurp` (Wayland)
  - [ ] Avaliar `gnome-screenshot` como alternativa
  - [ ] Avaliar `flameshot` para mais flexibilidade
- [ ] Implementar chamada de sistema no Rust
  - [ ] Usar `std::process::Command` para executar CLI
  - [ ] Salvar screenshot em diretório temporário
  - [ ] Implementar limpeza automática de arquivos temporários
- [ ] Criar função para codificar imagem em Base64
  - [ ] Ler arquivo de imagem
  - [ ] Converter para Base64
  - [ ] Expor função como comando Tauri

### 2.2 Atalho Global (Hotkey)
- [ ] Integrar crate `global-hotkey` no projeto Rust
- [ ] Registrar atalho global padrão (Ctrl + Alt + L)
- [ ] Conectar atalho à função de captura de tela
- [ ] Permitir personalização do atalho pelo usuário
- [ ] Tratar conflitos de atalhos com o sistema

---

## 🎨 Fase 3: Multimodalidade e UX

### 3.1 Análise Multimodal
- [ ] Baixar e configurar modelo multimodal no Ollama
  - [ ] Testar `llava:7b` ou `llava:13b`
  - [ ] Avaliar `bakllava` como alternativa
- [ ] Modificar função de comunicação para aceitar imagens
  - [ ] Suportar envio de Base64 + prompt de texto
  - [ ] Implementar streaming de resposta (se possível)
- [ ] Criar templates de prompts úteis para análise de tela
  - [ ] "Resuma o conteúdo desta imagem"
  - [ ] "Explique este conceito"
  - [ ] "Encontre erros neste código"
  - [ ] "Traduza este texto"

### 3.2 Experiência do Usuário (UX)
- [ ] Criar overlay de carregamento
  - [ ] Exibir progresso enquanto IA processa
  - [ ] Adicionar animação de loading
  - [ ] Permitir cancelamento da operação
- [ ] Implementar janela de resultado
  - [ ] Exibir resposta da IA de forma clara
  - [ ] Adicionar botão "Copiar resposta"
  - [ ] Adicionar botão "Nova análise"
  - [ ] Adicionar histórico de consultas (opcional para MVP)
- [ ] Implementar notificações do sistema
  - [ ] Notificar quando análise estiver completa
  - [ ] Notificar erros de forma amigável

### 3.3 Configurações e Preferências
- [ ] Criar tela de configurações
  - [ ] Escolha de modelo Ollama
  - [ ] Personalização de atalhos
  - [ ] Ativar/desativar notificações
  - [ ] Configurar API externa (opcional para MVP)
- [ ] Persistir configurações localmente

---

## 🧪 Fase 4: Testes e Polimento (Finalização MVP)

### 4.1 Testes
- [ ] Testar todas as funcionalidades no Fedora 43
- [ ] Testar com diferentes modelos Ollama
- [ ] Testar captura de tela em diferentes ambientes (Wayland/X11)
- [ ] Testar integração com tema do sistema
- [ ] Verificar consumo de recursos (CPU/RAM)

### 4.2 Documentação
- [ ] Documentar instalação e configuração
- [ ] Criar guia de uso básico
- [ ] Documentar dependências do sistema
- [ ] Adicionar troubleshooting comum

### 4.3 Build e Distribuição
- [ ] Configurar build de produção
- [ ] Criar AppImage ou Flatpak
- [ ] Testar instalação em sistema limpo
- [ ] Preparar release notes

---

## 🚀 Melhorias Futuras (Pós-MVP)

### 🔮 Recursos Avançados

#### Análise Contextual Inteligente
- [ ] **Detecção automática de contexto:** Identificar automaticamente o tipo de conteúdo na tela (código, PDF, vídeo, etc.) e ajustar o prompt
- [ ] **Modo "Assistir Aula":** Captura periódica da tela durante videoaulas com resumos automáticos
- [ ] **OCR aprimorado:** Integrar Tesseract para melhor extração de texto de imagens
- [ ] **Análise de diagramas:** Reconhecimento especializado de fluxogramas, mapas mentais e diagramas UML

#### Gestão de Conhecimento
- [ ] **Histórico persistente:** Banco de dados local (SQLite) para armazenar todas as análises
- [ ] **Tags e categorização:** Sistema de tags para organizar consultas por matéria/tema
- [ ] **Busca semântica:** Buscar em análises anteriores usando embeddings
- [ ] **Exportação:** Gerar PDFs ou Markdown com resumos de sessões de estudo
- [ ] **Integração com Obsidian/Notion:** Exportar anotações diretamente para apps de notas

#### Produtividade
- [ ] **Flashcards automáticos:** Gerar flashcards a partir de conteúdo analisado
- [ ] **Pomodoro integrado:** Timer de estudos com pausas automáticas
- [ ] **Estatísticas de estudo:** Dashboard com tempo de estudo, temas mais consultados, etc.
- [ ] **Modo foco:** Bloquear distrações enquanto estuda

#### Multimodalidade Expandida
- [ ] **Análise de áudio:** Transcrever e resumir áudios de aulas (Whisper local)
- [ ] **Análise de PDFs:** Ler e resumir PDFs diretamente sem captura de tela
- [ ] **Clipboard inteligente:** Analisar conteúdo copiado automaticamente
- [ ] **Seleção de área:** Capturar apenas parte da tela (região de interesse)

#### Colaboração e Sincronização
- [ ] **Sincronização opcional (P2P):** Syncthing ou similar para backup privado
- [ ] **Compartilhamento de prompts:** Biblioteca comunitária de prompts úteis
- [ ] **Modo colaborativo:** Compartilhar sessão de estudo com colegas (opcional)

### 🛠️ Melhorias Técnicas

#### Performance e Otimização
- [ ] **Cache de modelos:** Manter modelo Ollama em memória para respostas mais rápidas
- [ ] **Compressão de imagens:** Reduzir tamanho de screenshots antes de enviar à IA
- [ ] **Quantização de modelos:** Usar modelos quantizados (Q4, Q5) para melhor performance
- [ ] **GPU acceleration:** Suporte a CUDA/ROCm para quem tem GPU compatível
- [ ] **Background processing:** Processar análises em background sem bloquear UI

#### Flexibilidade e Extensibilidade
- [ ] **Sistema de plugins:** Permitir extensões da comunidade
- [ ] **API interna:** Permitir integração com outros apps via API local
- [ ] **Suporte a múltiplos LLMs:** Alternar entre Ollama, LM Studio, LocalAI
- [ ] **Fallback para APIs cloud:** Gemini, Claude, GPT como backup (opcional)
- [ ] **Scripts customizados:** Permitir usuários criarem ações automatizadas

#### Suporte Multiplataforma
- [ ] **Suporte a outras distros Linux:** Ubuntu, Arch, Debian
- [ ] **Suporte a X11:** Garantir compatibilidade com ambientes não-Wayland
- [ ] **Suporte a Windows:** Adaptar captura de tela e hotkeys
- [ ] **Suporte a macOS:** Usar APIs nativas do macOS

#### Segurança e Privacidade
- [ ] **Criptografia local:** Criptografar histórico e dados sensíveis
- [ ] **Modo incógnito:** Não salvar histórico de determinadas sessões
- [ ] **Filtros de conteúdo sensível:** Detectar e alertar sobre informações sensíveis
- [ ] **Audit log:** Registro de todas as análises para transparência
- [ ] **Sandbox de modelos:** Isolar execução do LLM por segurança

### 🎨 UI/UX Avançada

#### Interface
- [ ] **Temas personalizados:** Permitir temas além do light/dark
- [ ] **Layouts alternativos:** Mini-modo, sidebar, floating widget
- [ ] **Atalhos customizáveis:** Editor visual de atalhos de teclado
- [ ] **Comandos por voz:** Ativar Lumus e dar comandos por voz
- [ ] **Modo apresentação:** Interface minimalista para uso durante apresentações

#### Acessibilidade
- [ ] **Leitura de tela:** Suporte a screen readers
- [ ] **Alto contraste:** Temas de alto contraste
- [ ] **Tamanho de fonte ajustável:** Acessibilidade visual
- [ ] **Atalhos acessíveis:** Alternativas para usuários com limitações motoras

### 📚 Recursos Educacionais

#### Ferramentas de Aprendizado
- [ ] **Quiz generator:** Gerar questionários a partir de conteúdo estudado
- [ ] **Spaced repetition:** Sistema de repetição espaçada integrado
- [ ] **Mapa de conceitos:** Gerar mapas mentais automaticamente
- [ ] **Recomendações:** Sugerir recursos adicionais baseado no que está estudando
- [ ] **Modo professor:** Explicações passo-a-passo detalhadas

#### Integrações Acadêmicas
- [ ] **Citações automáticas:** Gerar citações ABNT/APA de fontes
- [ ] **Integração com Zotero:** Gerenciamento de referências
- [ ] **LaTeX support:** Reconhecer e formatar equações matemáticas
- [ ] **Code playground:** Executar snippets de código analisados

---

## 🎯 Métricas de Sucesso (MVP)

- [ ] Tempo de resposta < 3s para análise de texto
- [ ] Tempo de resposta < 10s para análise de imagem (llava:7b)
- [ ] Consumo de RAM < 2GB (incluindo modelo)
- [ ] Taxa de sucesso de captura de tela > 95%
- [ ] Integração visual perfeita com Gnome
- [ ] Zero coleta de dados externos

---

## 📝 Notas Técnicas Importantes

### Dependências do Sistema (Fedora 43)
```bash
# Rust toolchain (✅ já instalado)
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh

# Dependências Tauri (✅ já instalado)
sudo dnf install webkit2gtk4.1-devel openssl-devel curl wget libappindicator-gtk3 librsvg2-devel

# Bun (✅ projeto já usa Bun)
curl -fsSL https://bun.sh/install | bash

# Ollama (⏳ precisa instalar)
curl -fsSL https://ollama.com/install.sh | sh

# Screenshot tools (⏳ escolher e instalar um)
sudo dnf install grim slurp  # Wayland
sudo dnf install gnome-screenshot  # Gnome
```

### Estrutura de Código Sugerida
```
src-tauri/src/
├── main.rs              # Entry point
├── lib.rs               # Biblioteca principal
├── commands/            # Comandos Tauri
│   ├── mod.rs
│   ├── ollama.rs        # Comunicação com Ollama
│   ├── screenshot.rs    # Captura de tela
│   └── settings.rs      # Gerenciamento de configurações
├── hotkey.rs            # Sistema de hotkeys
└── utils/               # Utilitários
    ├── mod.rs
    ├── base64.rs        # Encoding
    └── system.rs        # Integrações OS

src/
├── components/          # Componentes React
│   ├── MainWindow.tsx
│   ├── TrayIcon.tsx
│   ├── ResultPanel.tsx
│   └── Settings.tsx
├── hooks/               # Custom hooks
│   └── useOllama.ts
├── services/            # Serviços frontend
│   └── tauri.ts
└── styles/              # Estilos
    └── theme.ts
```

### Considerações de Performance
- **Modelo recomendado inicial:** `llava:7b` (~4GB RAM)
- **Alternativa leve:** `llava:7b-q4` (~2.5GB RAM)
- **Para máquinas potentes:** `llava:13b` ou `llava:34b`
- **Formato de imagem:** JPEG com qualidade 85% para reduzir tamanho

### Considerações de UX
- Feedback visual imediato em todas as ações
- Animações suaves (< 200ms)
- Estados de erro claros e acionáveis
- Onboarding na primeira execução
- Shortcuts visíveis e descobríveis

---

## 📊 Resumo do Progresso

- ✅ **Fase 1.1**: 100% concluída (Configuração do Ambiente)
- 🔄 **Fase 1.2**: 0% (Interface Básica) - **PRÓXIMO PASSO**
- ⏳ **Fase 1.3**: 0% (Comunicação com Ollama)
- ⏳ **Fase 2**: 0% (Integração com OS)
- ⏳ **Fase 3**: 0% (Multimodalidade e UX)
- ⏳ **Fase 4**: 0% (Testes e Polimento)

**Última atualização:** Dezembro 2025
**Status:** MVP em desenvolvimento - Fase 1.1 completa, iniciando Fase 1.2

