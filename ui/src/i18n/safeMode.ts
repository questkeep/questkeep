import type { Translations } from ".";

const en = {
  banner:
    "Safe mode: plugins are switched off and the default theme is used. Nothing was changed or deleted. Restart Questkeep to leave safe mode.",
  managePlugins: "Manage plugins",
};

/** The always-visible notice of safe mode. */
export const safeMode: Translations<typeof en> = {
  en,
  de: {
    banner:
      "Abgesicherter Modus: Plugins sind ausgeschaltet und das Standard-Theme wird verwendet. Es wurde nichts geändert oder gelöscht. Starte Questkeep neu, um ihn zu verlassen.",
    managePlugins: "Plugins verwalten",
  },
  fr: {
    banner:
      "Mode sans échec : les plugins sont désactivés et le thème par défaut est utilisé. Rien n'a été modifié ni supprimé. Redémarrez Questkeep pour quitter ce mode.",
    managePlugins: "Gérer les plugins",
  },
  it: {
    banner:
      "Modalità provvisoria: i plugin sono disattivati e viene usato il tema predefinito. Non è stato modificato né eliminato nulla. Riavvia Questkeep per uscirne.",
    managePlugins: "Gestisci i plugin",
  },
  es: {
    banner:
      "Modo seguro: los complementos están desactivados y se usa el tema predeterminado. No se ha cambiado ni eliminado nada. Reinicia Questkeep para salir.",
    managePlugins: "Gestionar complementos",
  },
  pt: {
    banner:
      "Modo de segurança: os plugins estão desativados e o tema padrão é usado. Nada foi alterado ou excluído. Reinicie o Questkeep para sair.",
    managePlugins: "Gerenciar plugins",
  },
};
