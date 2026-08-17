export type StudyTemplate = {
  id: string;
  label: string;
  prompt: string;
};

export const DEFAULT_VISION_PROMPT =
  "Analise esta captura no contexto de estudo: explique o conteúdo, destaque o essencial e sugira o próximo passo.";

export const STUDY_TEMPLATES: StudyTemplate[] = [
  {
    id: "explain",
    label: "Explicar",
    prompt:
      "Explique o que aparece nesta tela como se eu estivesse estudando o assunto. Vá direto ao conteúdo, sem descrever o layout.",
  },
  {
    id: "summarize",
    label: "Resumir",
    prompt:
      "Resuma o conteúdo visível em tópicos claros. Destaque definições, fórmulas e o que vale anotar.",
  },
  {
    id: "quiz",
    label: "Perguntas",
    prompt:
      "Com base nesta tela, formule 3 a 5 perguntas de estudo e as respostas curtas. Foque no que o material está tentando ensinar.",
  },
  {
    id: "code",
    label: "Código",
    prompt:
      "Explique o código ou a interface técnica visível, passo a passo. Aponte o que cada parte faz e possíveis pegadinhas.",
  },
  {
    id: "translate",
    label: "Traduzir",
    prompt:
      "Traduza o conteúdo da tela para português e explique os termos importantes no contexto de estudo.",
  },
];
