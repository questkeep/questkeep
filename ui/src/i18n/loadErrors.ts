import type { Translations } from ".";

const en = {
  couldntLoad: (p: { name: string }) => `${p.name} couldn't load`,
  detailsInBell: "The details are in the notification bell.",
  retry: "Retry",
  gamePage: "Game page",
  pluginPage: "Plugin page",
  scriptEditor: "Script editor",
};

/** The error view of a page or dialog that failed to load (LoadError). */
export const loadErrors: Translations<typeof en> = {
  en,
  de: {
    couldntLoad: (p: { name: string }) => `${p.name} konnte nicht geladen werden`,
    detailsInBell: "Die Details stehen in der Benachrichtigungsglocke.",
    retry: "Erneut versuchen",
    gamePage: "Spielseite",
    pluginPage: "Plugin-Seite",
    scriptEditor: "Skript-Editor",
  },
  fr: {
    couldntLoad: (p: { name: string }) => `Impossible de charger : ${p.name}`,
    detailsInBell: "Les détails se trouvent dans la cloche des notifications.",
    retry: "Réessayer",
    gamePage: "Page du jeu",
    pluginPage: "Page de plugin",
    scriptEditor: "Éditeur de script",
  },
  it: {
    couldntLoad: (p: { name: string }) => `Impossibile caricare: ${p.name}`,
    detailsInBell: "I dettagli sono nella campanella delle notifiche.",
    retry: "Riprova",
    gamePage: "Pagina del gioco",
    pluginPage: "Pagina del plugin",
    scriptEditor: "Editor di script",
  },
  es: {
    couldntLoad: (p: { name: string }) => `No se pudo cargar: ${p.name}`,
    detailsInBell: "Los detalles están en la campana de notificaciones.",
    retry: "Reintentar",
    gamePage: "Página del juego",
    pluginPage: "Página del plugin",
    scriptEditor: "Editor de scripts",
  },
  pt: {
    couldntLoad: (p: { name: string }) => `Não foi possível carregar: ${p.name}`,
    detailsInBell: "Os detalhes estão no sino de notificações.",
    retry: "Tentar novamente",
    gamePage: "Página do jogo",
    pluginPage: "Página do plugin",
    scriptEditor: "Editor de scripts",
  },
};
