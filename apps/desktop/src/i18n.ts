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
  Charm: { en: 'Charm I', pt: 'Patuá I', shortPt: 'Patuá I', shortEn: 'Charm I' },
  Charm2: { en: 'Charm II', pt: 'Patuá II', shortPt: 'Patuá II', shortEn: 'Charm II' },
  Charm3: { en: 'Charm III', pt: 'Patuá III', shortPt: 'Patuá III', shortEn: 'Charm III' },
  Jewel: { en: 'Jewel', pt: 'Joia', shortPt: 'Joia', shortEn: 'Jewel' },
  Unknown: { en: 'Item', pt: 'Item', shortPt: 'Item', shortEn: 'Item' },
};

export interface CopyBundle {
  nav: {
    character: string;
    stash: string;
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
    updateGear: string;
    updateGearDone: string;
    updateGearBanner: string;
    savedFlash: string;
    lastUpdated: string;
    twoHandTag: string;
    oneHandTag: string;
    twoHandMirror: string;
    updateSkillsHint: string;
    scanSkillsBtn: string;
    scanningSkills: string;
    activeLinkTarget: string;
    equippedSkills: string;
    unlinkedGems: string;
    ctrlCOn: string;
    ctrlCOff: string;
    scan: string;
    scanning: string;
    paste: string;
    tabTriage: string;
    tabHeld: string;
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
    noHeld: string;
    equipDrop: string;
    useDrop: string;
    holdDrop: string;
    dismiss: string;
    verdictEquip: string;
    verdictUse: string;
    verdictStash: string;
    verdictCraft: string;
    verdictSkip: string;
    recEquip: string;
    recUse: string;
    recStash: string;
    recCraft: string;
    recSkip: string;
    cacheHit: string;
    analyzingCount: string;
    autoHideNote: string;
    jewelSocketsLabel: string;
    addCharm: string;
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
    youLabel: string;
    strategistLabel: string;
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
    chooseNext: string;
    reanalyzing: string;
    reanalyzeBtn: string;
    ptsAway: string;
    directNow: string;
    firstClick: string;
    ascTrialBadge: string;
    unspentPoints: string;
    nextPointLvl: string;
    connectedNowTitle: string;
    jewelSockets: string;
    emptySocket: string;
    socketJewelBtn: string;
    quest: string;
    respecs: string;
    exportBuild: string;
    empty: string;
    noMatches: string;
    openStrategist: string;
  };
  stash: {
    title: string;
    itemsCount: string;
    scanTab: string;
    scanningTab: string;
    uploadScan: string;
    captureCtrlC: string;
    captureDone: string;
    captureBanner: string;
    auditBtn: string;
    auditing: string;
    askGemsBtn: string;
    drawerGear: string;
    drawerGems: string;
    drawerSocketables: string;
    drawerCurrency: string;
    alertsHeading: string;
    useOne: string;
    viewGems: string;
    addManual: string;
    addSave: string;
    addNamePlaceholder: string;
    addQtyPlaceholder: string;
    addLvlPlaceholder: string;
    tagPlaceholder: string;
    addTag: string;
    reqLvl: string;
    unlockedNow: string;
    readyNow: string;
    spareJewelsHeading: string;
    auditPanelTitle: string;
    auditEmptyHint: string;
    hybridTip1: string;
    hybridTip2: string;
    hybridTip3: string;
    emptyGear: string;
    emptyGems: string;
    emptySocketables: string;
    emptyCurrency: string;
    auditEquipNow: string;
    auditKeepLater: string;
    auditCraftBase: string;
    auditSell: string;
    openStashPill: string;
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
    triageModelPlaceholder: string;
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
    gnomeBridgeTitle: string;
    gnomeBridgeActive: string;
    gnomeBridgeRelogin: string;
    gnomeBridgeInstall: string;
    cacheTitle: string;
    cacheClear: string;
    treeTitle: string;
    treeRefresh: string;
    ctrlCListenerLabel: string;
    englishNamesLabel: string;
    englishNamesOn: string;
    englishNamesOff: string;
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
    held: string;
    stashCaptured: string;
    stashScanned: string;
    skillsScanned: string;
    stashAudited: string;
    stashConsumed: string;
    cacheCleared: string;
    treeRefreshed: string;
    gnomeInstalled: string;
    passiveReanalyzed: string;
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
      stash: 'Baú',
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
      updateGear: 'Atualizar Equipamentos',
      updateGearDone: 'Concluir',
      updateGearBanner: 'Modo Atualização ativo — dê Ctrl+C nos seus itens equipados, patuás, joias e habilidades no jogo.',
      savedFlash: 'SALVO',
      lastUpdated: 'Salvo agora',
      twoHandTag: '2M',
      oneHandTag: '1M',
      twoHandMirror: '2 Mãos',
      updateSkillsHint: 'Ative Atualizar Equipamentos e dê Ctrl+C na Habilidade e depois nos Reforços dela — ou clique Scan Tela G.',
      scanSkillsBtn: 'Scan Tela G',
      scanningSkills: 'Lendo G...',
      activeLinkTarget: 'Alvo p/ Reforços',
      equippedSkills: 'Habilidades & Links',
      unlinkedGems: 'Outras Gemas',
      ctrlCOn: 'Ctrl+C Ativo',
      ctrlCOff: 'Ouvir Ctrl+C',
      scan: 'Scan',
      scanning: 'Lendo...',
      paste: 'Colar',
      tabTriage: 'Triagem',
      tabHeld: 'Baú',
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
      noTriage: 'Dê Ctrl+C em quantos drops quiser no jogo — eles entram aqui em paralelo.',
      noHeld: 'Clique em "Baú" na Triagem para colocar itens no seu Baú.',
      equipDrop: 'Equipar',
      useDrop: 'Usar',
      holdDrop: 'Baú',
      dismiss: 'Ignorar',
      verdictEquip: 'EQUIPAR',
      verdictUse: 'USAR',
      verdictStash: 'BAÚ',
      verdictCraft: 'CRAFT · BAÚ',
      verdictSkip: 'NÃO VALE',
      recEquip: 'Bom para equipar agora',
      recUse: 'Bom para usar agora',
      recStash: 'Bom para guardar no Baú',
      recCraft: 'Boa base — guarde no Baú para craftar',
      recSkip: 'Não vale a pena para a build — pode ignorar',
      cacheHit: 'Cache',
      analyzingCount: 'Analisando em paralelo',
      autoHideNote: 'Some em 5m se não colocar no Baú',
      jewelSocketsLabel: 'Joias da Árvore',
      addCharm: '+ Patuá',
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
      youLabel: 'Você',
      strategistLabel: 'Estrategista IA',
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
      nextUp: 'Próximas Opções (Grafo Real)',
      chooseNext: 'Escolher',
      reanalyzing: 'Reanalisando...',
      reanalyzeBtn: 'Reanalisar',
      ptsAway: 'pts',
      directNow: '1 pt · Direto',
      firstClick: '1º clique',
      ascTrialBadge: 'Ascensão (Trial)',
      unspentPoints: 'pts livres',
      nextPointLvl: '+1 pt no Nv.',
      connectedNowTitle: 'Conectadas Agora (1 pt)',
      jewelSockets: 'Encaixes de Joia Alocados',
      emptySocket: 'Joia não informada',
      socketJewelBtn: 'Colar Joia',
      quest: 'missão',
      respecs: 'reembolsos',
      exportBuild: 'Exportar .build',
      empty: 'Nenhuma passiva detectada no Client.txt.',
      noMatches: 'Nenhuma passiva encontrada.',
      openStrategist: 'Abrir Estrategista',
    },
    stash: {
      title: 'Baú Inteligente',
      itemsCount: 'itens',
      scanTab: 'Scan Aba',
      scanningTab: 'Lendo aba...',
      uploadScan: 'Enviar Print',
      captureCtrlC: 'Capturar Ctrl+C',
      captureDone: 'Concluir',
      captureBanner: 'Modo Baú ativo — dê Ctrl+C em equipamentos, joias, gemas, runas ou moedas para organizar automaticamente.',
      auditBtn: 'Auditar Baú',
      auditing: 'Auditando...',
      askGemsBtn: 'Qual gema cortar?',
      drawerGear: 'Equipamentos',
      drawerGems: 'Gemas',
      drawerSocketables: 'Runas & Joias',
      drawerCurrency: 'Moedas & Craft',
      alertsHeading: 'Ações Prontas do Baú',
      useOne: 'Usar 1×',
      viewGems: 'Ver Gemas',
      addManual: 'Adicionar',
      addSave: 'Salvar',
      addNamePlaceholder: 'Ex.: Exalted Orb, Storm Rune, Uncut Skill Gem...',
      addQtyPlaceholder: 'Qtd',
      addLvlPlaceholder: 'Nv.',
      tagPlaceholder: 'Aba 3, Boss, Venda...',
      addTag: 'Etiqueta',
      reqLvl: 'Req. Nv.',
      unlockedNow: 'Destravou!',
      readyNow: 'Pronto',
      spareJewelsHeading: 'Joias Reserva',
      auditPanelTitle: 'Auditoria do Intendente',
      auditEmptyHint: 'Clique em Auditar Baú para descobrir upgrades grátis com o que você já tem guardado.',
      hybridTip1: 'Abra Moedas, Runas ou Gemas no jogo e clique Scan Aba (ou cole um print com Ctrl+V).',
      hybridTip2: 'Use Capturar Ctrl+C ou clique em Baú na Triagem para guardar itens.',
      hybridTip3: 'Alertas de Level-Up e sockets vazios disparam automaticamente sem gastar IA.',
      emptyGear: 'Nenhum equipamento ou base guardado ainda. Clique em Baú na Triagem ou use Capturar Ctrl+C.',
      emptyGems: 'Nenhuma gema bruta ou reserva registrada. Abra a aba de Gemas e clique Scan Aba ou dê Ctrl+C.',
      emptySocketables: 'Nenhuma runa ou núcleo registrado. Abra Encaixáveis e clique Scan Aba ou dê Ctrl+C.',
      emptyCurrency: 'Nenhuma moeda ou essência registrada. Abra a aba de Moedas e clique Scan Aba.',
      auditEquipNow: 'Equipar Agora',
      auditKeepLater: 'Guardar',
      auditCraftBase: 'Base Craft',
      auditSell: 'Vender',
      openStashPill: 'Baú',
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
      modelLabel: 'Modelo Estrategista (opcional)',
      modelPlaceholder: 'Modelo Estrategista (padrão)',
      triageModelPlaceholder: 'Modelo Rápido Triagem <30s (opcional)',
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
      gnomeBridgeTitle: 'Bridge GNOME Wayland (Tela Cheia + Sem Borda)',
      gnomeBridgeActive: 'Ativa em Main.uiGroup',
      gnomeBridgeRelogin: 'Instalada — faça 1 logout/login no Ubuntu para ativar',
      gnomeBridgeInstall: 'Instalar Extensão GNOME',
      cacheTitle: 'Cache LRU de Triagem (500 itens em disco)',
      cacheClear: 'Limpar Cache',
      treeTitle: 'Árvore Oficial PoE 2 (Local)',
      treeRefresh: 'Atualizar Árvore GGG',
      ctrlCListenerLabel: 'Captura automática de Ctrl+C',
      englishNamesLabel: 'Nomes de itens, gemas e passivas sempre em Inglês',
      englishNamesOn: 'Inglês (PoE 2)',
      englishNamesOff: 'Idioma da UI',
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
      held: 'Colocado no Baú',
      stashCaptured: 'Salvo no Baú Inteligente',
      stashScanned: 'Aba do Baú lida com sucesso',
      skillsScanned: 'Habilidades lidas com sucesso',
      stashAudited: 'Auditoria do Baú concluída',
      stashConsumed: 'Estoque atualizado (-1)',
      cacheCleared: 'Cache LRU limpo',
      treeRefreshed: 'Árvore oficial PoE 2 atualizada',
      gnomeInstalled: 'Extensão GNOME instalada (faça 1 logout/login para ativar)',
      passiveReanalyzed: 'Próximas opções de passivas atualizadas',
      providerSaved: 'Provedor IA salvo',
      ctrlCOn: 'Captura Ctrl+C ativada',
      ctrlCOff: 'Captura Ctrl+C pausada',
      unavailable: 'Serviço local indisponível',
    },
  },
  en: {
    nav: {
      character: 'Character',
      stash: 'Stash',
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
      updateGear: 'Update Equipment',
      updateGearDone: 'Done',
      updateGearBanner: 'Update Mode active — press Ctrl+C on your equipped gear, charms, jewels, and skills in game.',
      savedFlash: 'SAVED',
      lastUpdated: 'Saved now',
      twoHandTag: '2H',
      oneHandTag: '1H',
      twoHandMirror: '2-Hand',
      updateSkillsHint: 'Enable Update Equipment and press Ctrl+C on a Skill, then its Supports — or click Scan G Screen.',
      scanSkillsBtn: 'Scan G Screen',
      scanningSkills: 'Scanning...',
      activeLinkTarget: 'Support Target',
      equippedSkills: 'Skills & Links',
      unlinkedGems: 'Other Gems',
      ctrlCOn: 'Ctrl+C Live',
      ctrlCOff: 'Watch Ctrl+C',
      scan: 'Scan',
      scanning: 'Scanning...',
      paste: 'Paste',
      tabTriage: 'Triage',
      tabHeld: 'Stash',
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
      noTriage: 'Press Ctrl+C on drops in game — they queue and evaluate in parallel.',
      noHeld: 'Click "Stash" on any triage drop to store it in your Smart Stash.',
      equipDrop: 'Equip',
      useDrop: 'Use',
      holdDrop: 'Stash',
      dismiss: 'Dismiss',
      verdictEquip: 'EQUIP',
      verdictUse: 'USE',
      verdictStash: 'STASH',
      verdictCraft: 'CRAFT · STASH',
      verdictSkip: 'SKIP',
      recEquip: 'Worth equipping now',
      recUse: 'Worth using now',
      recStash: 'Worth keeping in Stash',
      recCraft: 'Good base — store in Stash to craft',
      recSkip: 'Not worth it for your build — safe to ignore',
      cacheHit: 'Cached',
      analyzingCount: 'Evaluating in parallel',
      autoHideNote: 'Auto-hides after 5m unless stashed',
      jewelSocketsLabel: 'Tree Jewels',
      addCharm: '+ Charm',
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
      youLabel: 'You',
      strategistLabel: 'AI Strategist',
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
      nextUp: 'Next Options (Live Graph)',
      chooseNext: 'Choose',
      reanalyzing: 'Re-analyzing...',
      reanalyzeBtn: 'Re-analyze',
      ptsAway: 'pts',
      directNow: '1 pt · Now',
      firstClick: '1st click',
      ascTrialBadge: 'Ascendancy (Trial)',
      unspentPoints: 'pts free',
      nextPointLvl: '+1 pt at Lv.',
      connectedNowTitle: 'Connected Now (1 pt)',
      jewelSockets: 'Allocated Jewel Sockets',
      emptySocket: 'No jewel set',
      socketJewelBtn: 'Paste Jewel',
      quest: 'quest',
      respecs: 'respecs',
      exportBuild: 'Export .build',
      empty: 'No passives detected in Client.txt.',
      noMatches: 'No matching passives.',
      openStrategist: 'Open Strategist',
    },
    stash: {
      title: 'Smart Stash',
      itemsCount: 'items',
      scanTab: 'Scan Tab',
      scanningTab: 'Scanning...',
      uploadScan: 'Upload Image',
      captureCtrlC: 'Capture Ctrl+C',
      captureDone: 'Done',
      captureBanner: 'Stash Mode active — press Ctrl+C on gear, jewels, gems, runes, or currency stacks to auto-organize.',
      auditBtn: 'Audit Stash',
      auditing: 'Auditing...',
      askGemsBtn: 'Which gem to cut?',
      drawerGear: 'Equipment',
      drawerGems: 'Gems',
      drawerSocketables: 'Runes & Jewels',
      drawerCurrency: 'Currency & Craft',
      alertsHeading: 'Ready Stash Actions',
      useOne: 'Use 1×',
      viewGems: 'View Gems',
      addManual: 'Add Item',
      addSave: 'Save',
      addNamePlaceholder: 'e.g. Exalted Orb, Storm Rune, Uncut Skill Gem...',
      addQtyPlaceholder: 'Qty',
      addLvlPlaceholder: 'Lv.',
      tagPlaceholder: 'Tab 3, Boss, Sell...',
      addTag: 'Tag',
      reqLvl: 'Req. Lv.',
      unlockedNow: 'Unlocked!',
      readyNow: 'Ready',
      spareJewelsHeading: 'Spare Jewels',
      auditPanelTitle: 'Quartermaster Audit',
      auditEmptyHint: 'Run Audit Stash to find free upgrades, gem cuts, and safe sells using only what you already own.',
      hybridTip1: 'Open Currency, Socketables, or Gems in PoE 2 and click Scan Tab (or Ctrl+V a screenshot).',
      hybridTip2: 'Use Capture Ctrl+C or click Stash in Triage to store drops.',
      hybridTip3: 'Level-Up unlocks and empty-socket rune matches fire automatically with zero AI wait.',
      emptyGear: 'No stored equipment or bases yet. Click Stash in Triage or use Capture Ctrl+C.',
      emptyGems: 'No uncut or spare gems tracked yet. Open your Gem Tab and click Scan Tab or Ctrl+C.',
      emptySocketables: 'No runes or soul cores tracked yet. Open Socketables and click Scan Tab or Ctrl+C.',
      emptyCurrency: 'No currency or essences tracked yet. Open your Currency Tab and click Scan Tab.',
      auditEquipNow: 'Equip Now',
      auditKeepLater: 'Keep',
      auditCraftBase: 'Craft Base',
      auditSell: 'Sell',
      openStashPill: 'Stash',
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
      modelLabel: 'Strategist Model (optional)',
      modelPlaceholder: 'Strategist model (default)',
      triageModelPlaceholder: 'Fast Triage model <30s (optional)',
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
      gnomeBridgeTitle: 'GNOME Wayland Bridge (Fullscreen + Borderless)',
      gnomeBridgeActive: 'Active in Main.uiGroup',
      gnomeBridgeRelogin: 'Installed — log out/in once on Ubuntu to activate',
      gnomeBridgeInstall: 'Install GNOME Extension',
      cacheTitle: 'Triage Disk LRU Cache (500 items)',
      cacheClear: 'Clear Cache',
      treeTitle: 'Official PoE 2 Skill Tree (Local)',
      treeRefresh: 'Refresh GGG Tree',
      ctrlCListenerLabel: 'Automatic Ctrl+C Capture',
      englishNamesLabel: 'Always show item, gem & passive names in English',
      englishNamesOn: 'English (PoE 2)',
      englishNamesOff: 'Match UI Language',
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
      held: 'Moved to Smart Stash',
      stashCaptured: 'Saved to Smart Stash',
      stashScanned: 'Stash tab scanned',
      skillsScanned: 'Skills panel scanned',
      stashAudited: 'Smart Stash audit complete',
      stashConsumed: 'Stock updated (-1)',
      cacheCleared: 'LRU cache cleared',
      treeRefreshed: 'Official PoE 2 skill tree updated',
      gnomeInstalled: 'GNOME extension installed (log out/in once to activate)',
      passiveReanalyzed: 'Next passive options updated',
      providerSaved: 'AI provider saved',
      ctrlCOn: 'Ctrl+C watcher enabled',
      ctrlCOff: 'Ctrl+C watcher paused',
      unavailable: 'Local API unavailable',
    },
  },
};
