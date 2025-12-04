# Tauri + React + Typescript

This template should help get you started developing with Tauri, React and Typescript in Vite.

## Recommended IDE Setup

- [VS Code](https://code.visualstudio.com/) + [Tauri](https://marketplace.visualstudio.com/items?itemName=tauri-apps.tauri-vscode) + [rust-analyzer](https://marketplace.visualstudio.com/items?itemName=rust-lang.rust-analyzer)


# ✨ Lumus - O Assistente de Estudos Focado em Privacidade

## 🌟 Visão do Projeto

O **Lumus** será um assistente pessoal inteligente, rápido e focado em **privacidade**, projetado especificamente para o ambiente de estudos. Sua principal proposta de valor é executar uma Inteligência Artificial localmente para analisar o contexto do usuário (principalmente o conteúdo da tela) sem coletar dados passivamente.

A missão do Lumus é ser o *copiloto* de estudos definitivo, fornecendo insights, resumos e ações contextuais por demanda, mantendo o controle total sobre os dados do usuário.

## 🎯 Objetivos Centrais

1.  **Processamento Local (Ollama):** A principal funcionalidade deve ser alimentada por um modelo de linguagem grande (LLM) executado localmente via **Ollama**, garantindo velocidade e privacidade.
2.  **Integração Nativa (Fedora/Tauri):** Utilizar o **Tauri** com *backend* em **Rust** para criar um aplicativo leve e com profunda integração com o sistema operacional (Fedora 43).
3.  **Recurso Killer (Análise de Tela):** Implementar um atalho de teclado global para capturar a tela, enviar a imagem para a IA e receber uma resposta contextual ou executar uma ação pré-determinada.
4.  **Flexibilidade (API Opcional):** Manter a capacidade de alternar ou complementar o Ollama com uma API externa (como Gemini), caso o modelo local não seja suficiente para uma tarefa específica.

## ⚙️ Stack de Tecnologia (Tech Stack)

| Componente | Tecnologia | Justificativa |
| :--- | :--- | :--- |
| **Arquitetura** | **Tauri (Rust + Frontend)** | Leveza, segurança e performance nativa. |
| **Backend** | **Rust** | Gerenciamento de processos de sistema (screenshots), comunicação com APIs e *hotkey* global. |
| **Frontend/UI** | **React / TypeScript (com Vite)** | Rapidez no desenvolvimento da UI. |
| **LLM Local** | **Ollama** | Ferramenta padrão para rodar LLMs (e.g., LLaVA) de forma fácil e privada. |
| **Comunicação** | **API REST (Reqwest/Axios)** | Para comunicação com o Ollama e APIs externas. |
| **OS Target** | **Fedora 43 (e Linux)** | Foco inicial no ambiente do desenvolvedor. |

## 🛠️ Tarefas de Desenvolvimento (Roadmap Inicial)

### Fase 1: Configuração e Prova de Conceito (MVP)

1.  **Configuração do Ambiente:**
    * [ ] Inicializar um novo projeto Tauri (Rust + React/TS).
    * [ ] Configurar o ambiente de desenvolvimento no Fedora 43 (Rust toolchain, Node.js, etc.).
    * [ ] Criar a estrutura básica do frontend (uma janela simples e um campo de *input*, a janela deve ser flutuante e ser chamada tanto por atalho do teclado com conjunto de tecla como também com a nova tecla do copilot, além de ter ícone na tray do sistema), a interface também deve seguir o tema do sistema, para se integrar corretamente com a interface das demais aplicações da interface Gnome.
2.  **Comunicação com o Ollama:**
    * [ ] Criar uma função assíncrona (`#[tauri::command]`) no *backend* Rust para fazer requisições HTTP para a API do Ollama.
    * [ ] Implementar uma função de "ping" para verificar se o Ollama está rodando localmente.
    * [ ] Implementar a função básica de **geração de texto** no Rust e expô-la ao frontend (para testar a comunicação).

### Fase 2: Integração de Recursos do OS (O Coração do Lumus)

3.  **Captura de Tela (Rust/OS Integration):**
    * [ ] **Escolha do CLI:** Definir a ferramenta CLI ideal para *screenshots* no Fedora (e.g., `grim` + `slurp` para Wayland).
    * [ ] Implementar a chamada de sistema (`std::process::Command`) no Rust para executar o comando de *screenshot* e salvar o arquivo em um local temporário.
    * [ ] Criar uma função em Rust que lê o arquivo da imagem e o codifica para **Base64** para envio ao LLM.
4.  **Atalho Global (Hotkey):**
    * [ ] Integrar a *crate* Rust `global-hotkey` para registrar um atalho global (e.g., `Ctrl + Alt + L`).
    * [ ] Conectar o atalho à função de captura de tela.

### Fase 3: Multimodalidade e UI

5.  **Análise Multimodal:**
    * [ ] Configurar um modelo multimodal no Ollama (e.g., baixar o `llava:7b`).
    * [ ] Modificar a função de comunicação com o Ollama para aceitar a *string* Base64 da imagem e uma *prompt* de texto.
6.  **Experiência de Usuário (UX):**
    * [ ] Criar um *overlay* de interface para mostrar o progresso enquanto a IA processa a imagem.
    * [ ] Exibir o resultado da IA em uma janela flutuante ou pop-up, com opções de copiar/agir.