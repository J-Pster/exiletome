import { GearSlot, Language } from './types';

export const SLOT_LABELS: Record<GearSlot, { en: string; pt: string; shortPt: string; shortEn: string }> = {
  Weapon1: { en: 'Weapon I', pt: 'Arma I', shortPt: 'Arma I', shortEn: 'Wpn I' },
  Offhand1: { en: 'Offhand I', pt: 'Mão Sec. I', shortPt: 'Foco I', shortEn: 'Off I' },
  Weapon2: { en: 'Weapon II', pt: 'Arma II', shortPt: 'Arma II', shortEn: 'Wpn II' },
  Offhand2: { en: 'Offhand II', pt: 'Mão Sec. II', shortPt: 'Foco II', shortEn: 'Off II' },
  Helmet: { en: 'Helmet', pt: 'Elmo', shortPt: 'Elmo', shortEn: 'Helm' },
  BodyArmour: { en: 'Body Armour', pt: 'Peitoral', shortPt: 'Peitoral', shortEn: 'Body' },
  Gloves: { en: 'Gloves', pt: 'Luvas', shortPt: 'Luvas', shortEn: 'Gloves' },
  Boots: { en: 'Boots', pt: 'Botas', shortPt: 'Botas', shortEn: 'Boots' },
  Amulet: { en: 'Amulet', pt: 'Amuleto', shortPt: 'Amuleto', shortEn: 'Amulet' },
  Ring1: { en: 'Ring L', pt: 'Anel E', shortPt: 'Anel E', shortEn: 'Ring L' },
  Ring2: { en: 'Ring R', pt: 'Anel D', shortPt: 'Anel D', shortEn: 'Ring R' },
  Belt: { en: 'Belt', pt: 'Cinto', shortPt: 'Cinto', shortEn: 'Belt' },
  LifeFlask: { en: 'Life Flask', pt: 'Frasco Vida', shortPt: 'Vida', shortEn: 'Life' },
  ManaFlask: { en: 'Mana Flask', pt: 'Frasco Mana', shortPt: 'Mana', shortEn: 'Mana' },
  Charm: { en: 'Charm', pt: 'Patuá', shortPt: 'Patuá', shortEn: 'Charm' },
  Jewel: { en: 'Jewel', pt: 'Joia', shortPt: 'Joia', shortEn: 'Jewel' },
  Unknown: { en: 'Item', pt: 'Item', shortPt: 'Item', shortEn: 'Item' },
};

export interface CopyBundle {
  nav: {
    character: string;
    strategist: string;
    passives: string;
    overlay: string;
    secondScreen: string;
    commands: string;
    sync: string;
  };
  char: {
    lvl: string;
    act: string;
    set1: string;
    set2: string;
    emptySlot: string;
    noChar: string;
    noCharHint: string;
    modeEquip: string;
    modeEval: string;
    ctrlCOn: string;
    ctrlCOff: string;
    scan: string;
    scanning: string;
    paste: string;
    tabTriage: string;
    tabRoute: string;
    tabGems: string;
    inspectBack: string;
    remove: string;
    pasteSlot: string;
    ilvl: string;
    qual: string;
    sockets: string;
    noGems: string;
    noRoute: string;
    noTriage: string;
    equipDrop: string;
    dismiss: string;
    showMods: string;
    hideMods: string;
    vsEquipped: string;
    fire: string;
    cold: string;
    lightning: string;
    chaos: string;
    life: string;
    es: string;
  };
  strat: {
    aiRequired: string;
    chooseBuildTitle: string;
    generate3Paths: string;
    generatingPaths: string;
    customBuildTitle: string;
    customBuildSub: string;
    openCustomChat: string;
    backToPaths: string;
    pickPath: string;
    lockCustomBuild: string;
    savingBuild: string;
    providerSwitch: string;
    chatPlaceholder: string;
    send: string;
    thinking: string;
    quickUpgrade: string;
    quickNext5: string;
    quickGems: string;
    changeBuild: string;
    resetLedger: string;
    confirm: string;
    cancel: string;
    tabPassives: string;
    tabPriorities: string;
    tabGems: string;
    tabDecisions: string;
    showSummary: string;
    hideSummary: string;
    urgencyHigh: string;
    urgencyMed: string;
    urgencyLow: string;
    passivesLabel: string;
    gearLabel: string;
    gemsLabel: string;
    emptyPriorities: string;
    emptyGemPlan: string;
    emptyDecisions: string;
  };
  passives: {
    search: string;
    all: string;
    ascendancy: string;
    allocated: string;
    nextUp: string;
    quest: string;
    respecs: string;
    exportBuild: string;
    empty: string;
    noMatches: string;
    openStrategist: string;
  };
  overlay: {
    nextPassive: string;
    noPassive: string;
    levelUp: string;
    evaluating: string;
    readyHint: string;
    opacity: string;
    expandMods: string;
  };
  secondScreen: {
    title: string;
    gearCol: string;
    routeGemsCol: string;
    triageCol: string;
    nextPassives: string;
    gemsTitle: string;
  };
  settings: {
    title: string;
    tabCommands: string;
    tabAi: string;
    tabHud: string;
    keyboardGroup: string;
    controllerGroup: string;
    connected: string;
    disconnected: string;
    cmdCapture: string;
    cmdCaptureDesc: string;
    cmdAdvanced: string;
    cmdAdvancedDesc: string;
    cmdScan: string;
    cmdScanDesc: string;
    cmdOverlay: string;
    cmdOverlayDesc: string;
    cmdSecondScreen: string;
    cmdSecondScreenDesc: string;
    cmdClose: string;
    cmdCloseDesc: string;
    subGroup: string;
    apiGroup: string;
    cliReady: string;
    cliMissing: string;
    keySaved: string;
    apiKeyLabel: string;
    apiKeySaved: string;
    modelLabel: string;
    modelPlaceholder: string;
    signIn: string;
    save: string;
    test: string;
    testing: string;
    language: string;
    opacityLabel: string;
    openOverlay: string;
    closeOverlay: string;
    openSecond: string;
    closeSecond: string;
    exportBuild: string;
    copyJson: string;
    tosBadge: string;
    clientLog: string;
    buildDir: string;
    localApi: string;
    detected: string;
    missing: string;
  };
  paste: {
    title: string;
    placeholder: string;
    uploadImage: string;
    slotAuto: string;
    submitEquip: string;
    submitEval: string;
    emptyErr: string;
  };
  toast: {
    synced: string;
    copiedJson: string;
    exported: string;
    equipped: string;
    providerSaved: string;
    ctrlCOn: string;
    ctrlCOff: string;
    unavailable: string;
  };
}

export const COPY: Record<Language, CopyBundle> = {
  'pt-BR': {
    nav: {
      character: 'Personagem',
      strategist: 'Estrategista',
      passives: 'Passivas',
      overlay: 'Overlay',
      secondScreen: '2ª Tela',
      commands: 'Comandos',
      sync: 'Sincronizar',
    },
    char: {
      lvl: 'Nv.',
      act: 'Ato',
      set1: 'Conj. I',
      set2: 'Conj. II',
      emptySlot: 'Vazio',
      noChar: 'Nenhum personagem detectado',
      noCharHint: 'Entre no PoE 2 ou clique em Sincronizar.',
      modeEquip: 'Equipar',
      modeEval: 'Avaliar',
      ctrlCOn: 'Ctrl+C Ativo',
      ctrlCOff: 'Ouvir Ctrl+C',
      scan: 'Scan',
      scanning: 'Lendo...',
      paste: 'Colar',
      tabTriage: 'Triagem',
      tabRoute: 'Rota',
      tabGems: 'Gemas',
      inspectBack: 'Voltar',
      remove: 'Remover',
      pasteSlot: 'Colar item',
      ilvl: 'iLvl',
      qual: 'Qual.',
      sockets: 'Encaixes',
      noGems: 'Dê Ctrl+C em suas gemas no PoE 2.',
      noRoute: 'Defina sua build no Estrategista.',
      noTriage: 'Dê Ctrl+C em um drop ou aperte Scan para avaliar.',
      equipDrop: 'Equipar',
      dismiss: 'Ignorar',
      showMods: 'Afixos',
      hideMods: 'Ocultar',
      vsEquipped: 'vs',
      fire: 'Fogo',
      cold: 'Gelo',
      lightning: 'Raio',
      chaos: 'Caos',
      life: 'Vida',
      es: 'ES',
    },
    strat: {
      aiRequired: 'Conecte sua IA',
      chooseBuildTitle: 'Escolha o Caminho da Build',
      generate3Paths: 'Gerar 3 Caminhos',
      generatingPaths: 'Analisando...',
      customBuildTitle: 'Personalizar com IA',
      customBuildSub: 'Converse com a IA para montar sua própria build.',
      openCustomChat: 'Personalizar',
      backToPaths: 'Ver 3 Caminhos',
      pickPath: 'Escolher e Salvar',
      lockCustomBuild: 'Salvar Build',
      savingBuild: 'Salvando...',
      providerSwitch: 'Provedor IA',
      chatPlaceholder: 'Pergunte sobre upgrades, crafts, passivas ou gemas...',
      send: 'Enviar',
      thinking: 'Pensando...',
      quickUpgrade: 'Próximo upgrade?',
      quickNext5: 'Próximas 5 passivas?',
      quickGems: 'Revisar gemas',
      changeBuild: 'Trocar Build',
      resetLedger: 'Limpar',
      confirm: 'Confirmar',
      cancel: 'Cancelar',
      tabPassives: 'Passivas',
      tabPriorities: 'Prioridades',
      tabGems: 'Gemas',
      tabDecisions: 'Notas',
      showSummary: 'Resumo',
      hideSummary: 'Ocultar',
      urgencyHigh: 'Alta',
      urgencyMed: 'Média',
      urgencyLow: 'Baixa',
      passivesLabel: 'passivas',
      gearLabel: 'itens',
      gemsLabel: 'gemas',
      emptyPriorities: 'Nenhuma prioridade definida.',
      emptyGemPlan: 'Nenhum plano de gemas salvo.',
      emptyDecisions: 'Nenhuma decisão registrada.',
    },
    passives: {
      search: 'Filtrar passivas...',
      all: 'Todas',
      ascendancy: 'Ascensão',
      allocated: 'Alocadas',
      nextUp: 'Próximas na Rota',
      quest: 'missão',
      respecs: 'reembolsos',
      exportBuild: 'Exportar .build',
      empty: 'Nenhuma passiva detectada no Client.txt.',
      noMatches: 'Nenhuma passiva encontrada.',
      openStrategist: 'Abrir Estrategista',
    },
    overlay: {
      nextPassive: 'Próxima Passiva',
      noPassive: 'Sem rota definida',
      levelUp: 'Subiu de Nível!',
      evaluating: 'Avaliando...',
      readyHint: 'Ctrl+C ou LB+RB+Y',
      opacity: 'Transparência',
      expandMods: 'Afixos',
    },
    secondScreen: {
      title: 'ExileTome · 2ª Tela',
      gearCol: 'Equipamento',
      routeGemsCol: 'Rota & Gemas',
      triageCol: 'Triagem IA',
      nextPassives: 'Próximas Passivas',
      gemsTitle: 'Gemas',
    },
    settings: {
      title: 'Comandos & Ajustes',
      tabCommands: 'Comandos',
      tabAi: 'Provedor IA',
      tabHud: 'HUD & Sistema',
      keyboardGroup: 'Teclado (No PoE 2)',
      controllerGroup: 'Controle (Somente Leitura)',
      connected: 'Conectado',
      disconnected: 'Sem controle',
      cmdCapture: 'Copiar / Avaliar Item ou Gema',
      cmdCaptureDesc: 'No jogo com cursor sobre item ou gema',
      cmdAdvanced: 'Detalhes Completos (Tiers)',
      cmdAdvancedDesc: 'Copia afixos com tiers e ranges',
      cmdScan: 'Scan de Tela com IA (Vision)',
      cmdScanDesc: 'Lê tooltip na tela sem teclado',
      cmdOverlay: 'Overlay Translúcido',
      cmdOverlayDesc: 'Mostra/oculta HUD sobre o jogo',
      cmdSecondScreen: 'Abrir / Fechar 2ª Tela',
      cmdSecondScreenDesc: 'Painel completo no monitor secundário',
      cmdClose: 'Fechar Lente / Modal',
      cmdCloseDesc: 'Retorna instantaneamente ao jogo',
      subGroup: 'Assinatura (CLI Oficial)',
      apiGroup: 'Chave de API',
      cliReady: 'Instalado',
      cliMissing: 'Não encontrado',
      keySaved: 'Salva',
      apiKeyLabel: 'Chave de API',
      apiKeySaved: 'Chave salva (digite para trocar)',
      modelLabel: 'Modelo (opcional)',
      modelPlaceholder: 'Padrão do provedor',
      signIn: 'Login CLI',
      save: 'Salvar',
      test: 'Testar',
      testing: 'Testando...',
      language: 'Idioma',
      opacityLabel: 'Opacidade do Overlay',
      openOverlay: 'Abrir Overlay',
      closeOverlay: 'Fechar Overlay',
      openSecond: 'Abrir 2ª Tela',
      closeSecond: 'Fechar 2ª Tela',
      exportBuild: 'Exportar .build',
      copyJson: 'Copiar JSON',
      tosBadge: '100% ToS-Safe (Passivo)',
      clientLog: 'Client.txt',
      buildDir: 'BuildPlanner',
      localApi: 'API Local',
      detected: 'OK',
      missing: 'Ausente',
    },
    paste: {
      title: 'Colar Item, Gema ou Print',
      placeholder: 'Cole o texto do Ctrl+C ou aperte Ctrl+V com um print...',
      uploadImage: 'Enviar Print',
      slotAuto: 'Encaixe automático',
      submitEquip: 'Equipar',
      submitEval: 'Avaliar com IA',
      emptyErr: 'Cole um item do PoE 2 ou envie um print.',
    },
    toast: {
      synced: 'Client.txt sincronizado',
      copiedJson: 'JSON copiado',
      exported: 'Arquivo .build exportado',
      equipped: 'Item equipado no personagem',
      providerSaved: 'Provedor IA salvo',
      ctrlCOn: 'Captura Ctrl+C ativada',
      ctrlCOff: 'Captura Ctrl+C pausada',
      unavailable: 'Serviço local indisponível',
    },
  },
  en: {
    nav: {
      character: 'Character',
      strategist: 'Strategist',
      passives: 'Passives',
      overlay: 'Overlay',
      secondScreen: '2nd Screen',
      commands: 'Commands',
      sync: 'Sync',
    },
    char: {
      lvl: 'Lv.',
      act: 'Act',
      set1: 'Set I',
      set2: 'Set II',
      emptySlot: 'Empty',
      noChar: 'No character detected',
      noCharHint: 'Log into PoE 2 or click Sync.',
      modeEquip: 'Equip',
      modeEval: 'Evaluate',
      ctrlCOn: 'Ctrl+C Live',
      ctrlCOff: 'Watch Ctrl+C',
      scan: 'Scan',
      scanning: 'Scanning...',
      paste: 'Paste',
      tabTriage: 'Triage',
      tabRoute: 'Route',
      tabGems: 'Gems',
      inspectBack: 'Back',
      remove: 'Remove',
      pasteSlot: 'Paste item',
      ilvl: 'iLvl',
      qual: 'Qual',
      sockets: 'Sockets',
      noGems: 'Press Ctrl+C on gems in PoE 2.',
      noRoute: 'Set your build in Strategist.',
      noTriage: 'Press Ctrl+C on a drop or Scan to evaluate.',
      equipDrop: 'Equip',
      dismiss: 'Dismiss',
      showMods: 'Affixes',
      hideMods: 'Hide',
      vsEquipped: 'vs',
      fire: 'Fire',
      cold: 'Cold',
      lightning: 'Light.',
      chaos: 'Chaos',
      life: 'Life',
      es: 'ES',
    },
    strat: {
      aiRequired: 'Connect AI Provider',
      chooseBuildTitle: 'Choose Your Build Path',
      generate3Paths: 'Generate 3 Paths',
      generatingPaths: 'Analyzing...',
      customBuildTitle: 'Custom with AI',
      customBuildSub: 'Chat with AI to design a custom build.',
      openCustomChat: 'Customize',
      backToPaths: '3 Build Paths',
      pickPath: 'Choose & Save',
      lockCustomBuild: 'Save Build',
      savingBuild: 'Saving...',
      providerSwitch: 'AI Provider',
      chatPlaceholder: 'Ask about upgrades, crafts, passives, or gems...',
      send: 'Send',
      thinking: 'Thinking...',
      quickUpgrade: 'Next upgrade?',
      quickNext5: 'Next 5 passives?',
      quickGems: 'Review gems',
      changeBuild: 'Change Build',
      resetLedger: 'Reset',
      confirm: 'Confirm',
      cancel: 'Cancel',
      tabPassives: 'Passives',
      tabPriorities: 'Priorities',
      tabGems: 'Gems',
      tabDecisions: 'Notes',
      showSummary: 'Summary',
      hideSummary: 'Hide',
      urgencyHigh: 'High',
      urgencyMed: 'Med',
      urgencyLow: 'Low',
      passivesLabel: 'passives',
      gearLabel: 'items',
      gemsLabel: 'gems',
      emptyPriorities: 'No slot priorities yet.',
      emptyGemPlan: 'No target gem plan yet.',
      emptyDecisions: 'No logged decisions.',
    },
    passives: {
      search: 'Filter passives...',
      all: 'All',
      ascendancy: 'Ascendancy',
      allocated: 'Allocated',
      nextUp: 'Next on Route',
      quest: 'quest',
      respecs: 'respecs',
      exportBuild: 'Export .build',
      empty: 'No passives detected in Client.txt.',
      noMatches: 'No matching passives.',
      openStrategist: 'Open Strategist',
    },
    overlay: {
      nextPassive: 'Next Passive',
      noPassive: 'No route set',
      levelUp: 'Level Up!',
      evaluating: 'Evaluating...',
      readyHint: 'Ctrl+C or LB+RB+Y',
      opacity: 'Opacity',
      expandMods: 'Mods',
    },
    secondScreen: {
      title: 'ExileTome · 2nd Screen',
      gearCol: 'Equipment',
      routeGemsCol: 'Route & Gems',
      triageCol: 'AI Triage',
      nextPassives: 'Next Passives',
      gemsTitle: 'Gems',
    },
    settings: {
      title: 'Commands & Settings',
      tabCommands: 'Commands',
      tabAi: 'AI Provider',
      tabHud: 'HUD & System',
      keyboardGroup: 'Keyboard (In PoE 2)',
      controllerGroup: 'Controller (Read-Only)',
      connected: 'Connected',
      disconnected: 'Not detected',
      cmdCapture: 'Copy / Evaluate Item or Gem',
      cmdCaptureDesc: 'Hover item or gem in game',
      cmdAdvanced: 'Full Tooltip (Tiers)',
      cmdAdvancedDesc: 'Copies tier & roll ranges',
      cmdScan: 'AI Vision Screen Scan',
      cmdScanDesc: 'Reads hovered tooltip without keyboard',
      cmdOverlay: 'Semi-Transparent Overlay',
      cmdOverlayDesc: 'Toggles HUD over the game',
      cmdSecondScreen: 'Toggle 2nd-Screen Monitor',
      cmdSecondScreenDesc: 'Full companion cockpit on 2nd display',
      cmdClose: 'Close Lens / Modal',
      cmdCloseDesc: 'Instantly dismiss inspection view',
      subGroup: 'Subscription (Official CLI)',
      apiGroup: 'API Key',
      cliReady: 'Installed',
      cliMissing: 'Not found',
      keySaved: 'Saved',
      apiKeyLabel: 'API Key',
      apiKeySaved: 'Key saved (enter to replace)',
      modelLabel: 'Model (optional)',
      modelPlaceholder: 'Provider default',
      signIn: 'CLI Sign In',
      save: 'Save',
      test: 'Test',
      testing: 'Testing...',
      language: 'Language',
      opacityLabel: 'Overlay Opacity',
      openOverlay: 'Open Overlay',
      closeOverlay: 'Close Overlay',
      openSecond: 'Open 2nd Screen',
      closeSecond: 'Close 2nd Screen',
      exportBuild: 'Export .build',
      copyJson: 'Copy JSON',
      tosBadge: '100% ToS-Safe (Read-Only)',
      clientLog: 'Client.txt',
      buildDir: 'BuildPlanner',
      localApi: 'Local API',
      detected: 'OK',
      missing: 'Missing',
    },
    paste: {
      title: 'Paste Item, Gem, or Screenshot',
      placeholder: 'Paste Ctrl+C text or press Ctrl+V with a screenshot...',
      uploadImage: 'Upload Image',
      slotAuto: 'Auto-detect slot',
      submitEquip: 'Equip',
      submitEval: 'Evaluate with AI',
      emptyErr: 'Paste a PoE 2 item or upload a screenshot.',
    },
    toast: {
      synced: 'Client.txt synced',
      copiedJson: 'Snapshot JSON copied',
      exported: '.build file exported',
      equipped: 'Item equipped on character',
      providerSaved: 'AI provider saved',
      ctrlCOn: 'Ctrl+C watcher enabled',
      ctrlCOff: 'Ctrl+C watcher paused',
      unavailable: 'Local API unavailable',
    },
  },
};
