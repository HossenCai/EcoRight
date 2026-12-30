/* ============================================================
   EcoRight — user web app logic
   ============================================================ */
(() => {
  'use strict';

  const STORAGE = {
    settings: 'ecoright_settings_v2',
    session: 'ecoright_session_v1',
    legacySessionOwner: 'ecoright_session_legacy_owner_v1',
    sessions: 'ecoright_session_v2:',
    // History is cached per session; the old global key is purged on load so
    // records from a previous session are never shown to the next one.
    legacyHistory: 'ecoright_history_cache_v1',
  };

  function historyCacheKey(scope = state) {
    return `ecoright_history_cache_v3:${encodeURIComponent(scope.apiBase)}:${scope.sessionId}`;
  }

  const sessions = new Map();

  function normalizeApiBase(value) {
    const url = new URL(value.trim());
    if (!['http:', 'https:'].includes(url.protocol) || /^https?:\/\/[^/]*@/i.test(url.href)) {
      throw new Error('Invalid API address');
    }
    return url.origin + url.pathname.replace(/\/+$/, '');
  }

  function sessionForApi(base, migrate = false) {
    if (sessions.has(base)) return sessions.get(base);
    let id = newSessionId();
    try {
      const key = STORAGE.sessions + encodeURIComponent(base);
      const stored = localStorage.getItem(key);
      const legacy = migrate && localStorage.getItem(STORAGE.session);
      const owner = localStorage.getItem(STORAGE.legacySessionOwner);
      if (legacy && !owner) localStorage.setItem(STORAGE.legacySessionOwner, base);
      if (stored) id = stored;
      else if (legacy && (!owner || owner === base)) {
        // Claim before adopting: a failed removal must not migrate this ID to B.
        localStorage.setItem(STORAGE.legacySessionOwner, base);
        id = legacy;
      }
      localStorage.setItem(key, id);
      if (legacy) {
        localStorage.removeItem(STORAGE.session);
        // The previous cache had no API identity; discard rather than guess.
        localStorage.removeItem(`ecoright_history_cache_v2:${legacy}`);
      }
    } catch { /* In-memory sessions still stay isolated when storage is unavailable. */ }
    sessions.set(base, id);
    return id;
  }

  function requestScope() {
    return { apiBase: state.apiBase, sessionId: state.sessionId, generation: state.generation };
  }

  function isCurrentScope(scope) {
    return scope.generation === state.generation && scope.apiBase === state.apiBase && scope.sessionId === state.sessionId;
  }

  const VERSION = '0.1.0';

  const state = {
    lang: 'en',
    theme: 'system',
    apiBase: '',
    consent: false,
    sessionId: '',
    generation: 0,
    selectedFile: null,
    previewUrl: null,
    currentResponse: null,
    history: [],
    view: 'home',
    recognition: null,
    recognizing: false,
  };

  const $ = (sel, root = document) => root.querySelector(sel);
  const $$ = (sel, root = document) => Array.from(root.querySelectorAll(sel));

  /* ---------------- i18n ---------------- */

  const I18N = {
    en: {
      navClassify: 'Classify', navHistory: 'History', navInsights: 'Insights',
      navHome: 'Home', navSettings: 'Settings',
      eyebrow: 'Singapore 3-bin system',
      heroTitle1: 'Know your bin,', heroTitle2: 'instantly.',
      heroLede: "Snap a photo of anything you're about to throw away. EcoRight identifies the item, tells you the right bin, and explains why — in English, Chinese, Malay or Tamil.",
      point1: 'Recyclable · Non-recyclable · Garden · Special',
      point2: 'Four languages', point3: 'Works on any phone',
      cardTitle: 'Classify a waste item', cardHint: 'JPG / PNG · up to 10 MB',
      dropTitle: 'Take a photo or drop an image', dropSub: "We'll figure out which bin it belongs in.",
      takePhoto: 'Take photo', chooseAlbum: 'Choose image',
      questionLabel: 'Anything specific you want to know?', optional: 'optional',
      questionPlaceholder: 'e.g. Can I recycle this pizza box?',
      analyze: 'Analyze waste', analyzing: 'Analyzing…',
      consentNote: 'Photos are sent to our server and an AI provider to identify the item. Opt in to help improve EcoRight.',
      loadingTitle: 'Looking at your item…', loadingSub: "Checking Singapore's recycling rules. This usually takes a few seconds.",
      resultsTitle: 'What to do with it', newScan: 'New scan',
      statTime: 'Processing time', statConfidence: 'Avg confidence', statItems: 'Items found',
      followupTitle: 'Still not sure?', followupSub: "Ask a follow-up about this item. We'll re-check the photo with your question.",
      followupPlaceholder: "e.g. What if it's covered in food?", ask: 'Ask',
      howTitle: 'Three seconds to the right bin', howSub: 'No sign-up. No bin-guessing. Just a clear answer.',
      step1Title: 'Snap or upload', step1Text: 'Point your camera at the item, or drop in a photo from your gallery.',
      step2Title: 'Let EcoRight look', step2Text: "Our vision model identifies each item and checks it against Singapore's rules.",
      step3Title: 'Get the bin and the why', step3Text: 'See the bin, the reason, and any prep instructions — like rinsing or flattening.',
      historyTitle: 'Your scan history', historyLede: 'Every classification is saved here with its photo and result, so you can check back before bin day.',
      searchPlaceholder: 'Search items or questions…', filterAll: 'All categories',
      catRecyclable: 'Recyclable', catNonRecyclable: 'Non-recyclable', catGarden: 'Garden waste', catSpecial: 'Special waste',
      refresh: 'Refresh', clearAll: 'Clear',
      emptyHistoryTitle: 'No scans yet', emptyHistoryText: 'Classify your first item and it will show up here.', startScanning: 'Start scanning',
      insightsTitle: 'Your waste, in numbers', insightsLede: "A quick read on what you've been throwing away and how much of it can be recycled.",
      statTotal: 'Total scans', statRecyclable: 'Recyclable', statConfidence2: 'Avg confidence', acrossAllScans: 'across all scans',
      statWeek: 'This week', scans: 'scans', categoryMix: 'Category mix', categoryMixHint: 'by item count',
      items: 'items', item: 'item', topItems: 'Most scanned items', topItemsHint: 'top 6', noDataYet: 'No data yet — scan something first.',
      weeklyActivity: 'Last 7 days', weeklyHint: 'scans per day',
      settingsTitle: 'Settings', serverTitle: 'Server', serverDesc: 'The EcoRight API this app talks to.', test: 'Test',
      languageTitle: 'Language', languageDesc: 'Answers and interface language.',
      appearanceTitle: 'Appearance', darkMode: 'Dark mode', darkModeDesc: 'Follow your system by default.',
      privacyTitle: 'Privacy & data', consentTitle: 'Help improve EcoRight',
      consentDesc: 'Keep photos, results and questions to improve the model. Classification always sends your photo to our server and an AI provider; this controls training use. Scans stay in your history until deleted.',
      privacyNote: 'Off: scans are still classified, but nothing is kept for training. You can delete any scan from your history.',
      privacyPolicyLink: 'Read the privacy policy',
      clearLocal: 'Clear local data',
      aboutTitle: 'About', aboutText: "EcoRight helps Singapore households sort waste into the blue recycling bin, the general waste bin, the garden waste bin, or special drop-off points.",
      version: 'Version',
      binLabel: 'Bin', whyLabel: 'Why', howLabel: 'Before you bin it', confidence: 'Confidence',
      wasThisRight: 'Was this right?', yes: 'Yes', no: 'No', correct: 'Correct it',
      correctionTitle: 'What should the answer be?', correctionNote: 'Add a note (optional)',
      submit: 'Submit', cancel: 'Cancel', delete: 'Delete', confirmDelete: 'Delete this scan? This removes the photo and its data.',
      confirmClear: 'Clear all scans? This removes every photo and its data from the server.',
      feedbackThanks: 'Thanks — that helps.', correctionThanks: 'Thanks, your correction was recorded.',
      deleted: 'Scan deleted.', cleared: 'All scans cleared.', historyCleared: 'Local history cleared.',
      serverOk: 'Connected — API is healthy.', serverFail: 'Could not reach the API.', configSaved: 'Settings saved.',
      errorNoImage: 'Choose a photo first.', errorFileType: 'Please use a JPG or PNG image.',
      errorFileSize: 'That image is larger than 10 MB.', errorNetwork: 'Network error. Check the server address in Settings.',
      errorServer: 'The server could not process this image.', errorNoItems: 'No waste items were identified. Try a clearer photo.',
      noResults: 'No results', scannedOn: 'Scanned', questionAsked: 'Question', deleteScan: 'Delete scan',
      languageName: 'English', offlineHistory: 'Showing cached history — the server is unreachable.',
      selectCategory: 'Choose the correct category', itemsFound: 'items found', itemFound: 'item found',
      tapToView: 'Tap a card to see the full result.', resultFor: 'Result for',
    },
    zh: {
      navClassify: '识别', navHistory: '历史', navInsights: '统计',
      navHome: '首页', navSettings: '设置',
      eyebrow: '新加坡三色桶分类',
      heroTitle1: '一眼看懂，', heroTitle2: '该扔哪个桶。',
      heroLede: '拍下你要扔的东西，EcoRight 会识别物品、告诉你正确的垃圾桶，并解释原因——支持中英文、马来文和淡米尔文。',
      point1: '可回收 · 不可回收 · 花园垃圾 · 特殊垃圾',
      point2: '四种语言', point3: '手机电脑都能用',
      cardTitle: '识别一件垃圾', cardHint: 'JPG / PNG · 最大 10 MB',
      dropTitle: '拍照或拖入图片', dropSub: '我们来判断它属于哪个桶。',
      takePhoto: '拍照', chooseAlbum: '选择图片',
      questionLabel: '想特别了解什么？', optional: '可选',
      questionPlaceholder: '例如：这个披萨盒可以回收吗？',
      analyze: '开始识别', analyzing: '识别中…',
      consentNote: '照片会发送到我们的服务器和 AI 服务商进行识别。可选择是否保留用于改进 EcoRight。',
      loadingTitle: '正在查看你的物品…', loadingSub: '正在对照新加坡分类规则，通常只需几秒。',
      resultsTitle: '该怎么处理', newScan: '重新扫描',
      statTime: '处理时间', statConfidence: '平均置信度', statItems: '识别数量',
      followupTitle: '还有疑问？', followupSub: '针对这件物品继续提问，我们会结合问题重新查看照片。',
      followupPlaceholder: '例如：如果沾了食物还能回收吗？', ask: '提问',
      howTitle: '三秒找到正确的桶', howSub: '无需注册，不用猜，直接给答案。',
      step1Title: '拍照或上传', step1Text: '用相机对准物品，或从相册选择一张照片。',
      step2Title: '交给 EcoRight', step2Text: '视觉模型识别每件物品，并对照新加坡分类规则。',
      step3Title: '得到桶和原因', step3Text: '查看应投放的桶、原因，以及冲洗、压扁等处理建议。',
      historyTitle: '扫描历史', historyLede: '每次识别都会连同照片和结果保存，方便你扔垃圾前回看。',
      searchPlaceholder: '搜索物品或问题…', filterAll: '全部类别',
      catRecyclable: '可回收物', catNonRecyclable: '不可回收物', catGarden: '花园垃圾', catSpecial: '特殊垃圾',
      refresh: '刷新', clearAll: '清空',
      emptyHistoryTitle: '还没有扫描记录', emptyHistoryText: '识别第一件物品后，记录会出现在这里。', startScanning: '开始扫描',
      insightsTitle: '你的垃圾数据', insightsLede: '快速了解你扔了什么，以及其中有多少可以回收。',
      statTotal: '总扫描数', statRecyclable: '可回收比例', statConfidence2: '平均置信度', acrossAllScans: '全部扫描',
      statWeek: '本周', scans: '次扫描', categoryMix: '类别分布', categoryMixHint: '按物品数量',
      items: '件物品', item: '件', topItems: '最常扫描的物品', topItemsHint: '前 6 名', noDataYet: '暂无数据——先扫描一件物品吧。',
      weeklyActivity: '最近 7 天', weeklyHint: '每天扫描次数',
      settingsTitle: '设置', serverTitle: '服务器', serverDesc: '本应用连接的 EcoRight API 地址。', test: '测试',
      languageTitle: '语言', languageDesc: '回答与界面语言。',
      appearanceTitle: '外观', darkMode: '深色模式', darkModeDesc: '默认跟随系统。',
      privacyTitle: '隐私与数据', consentTitle: '帮助改进 EcoRight',
      consentDesc: '保留照片、识别结果和问题，用于改进模型。识别始终会把照片发送到我们的服务器和 AI 服务商；此开关决定是否用于训练，历史记录会保留到你删除。',
      privacyNote: '关闭后仍会正常识别，但不会保留用于训练。你可以随时在历史记录中删除扫描。',
      privacyPolicyLink: '阅读隐私政策',
      clearLocal: '清除本地数据',
      aboutTitle: '关于', aboutText: 'EcoRight 帮助新加坡家庭把垃圾分类到蓝色回收桶、普通垃圾桶、花园垃圾桶或特殊回收点。',
      version: '版本',
      binLabel: '垃圾桶', whyLabel: '原因', howLabel: '投放前处理', confidence: '置信度',
      wasThisRight: '结果准确吗？', yes: '准确', no: '不准确', correct: '纠正',
      correctionTitle: '正确答案是什么？', correctionNote: '补充说明（可选）',
      submit: '提交', cancel: '取消', delete: '删除', confirmDelete: '删除这条扫描？照片和数据都会被移除。',
      confirmClear: '清空全部扫描？服务器上的照片和数据都会被移除。',
      feedbackThanks: '感谢反馈！', correctionThanks: '感谢，纠正已记录。',
      deleted: '已删除。', cleared: '已清空全部扫描。', historyCleared: '本地历史已清除。',
      serverOk: '连接成功——API 正常。', serverFail: '无法连接 API。', configSaved: '设置已保存。',
      errorNoImage: '请先选择一张图片。', errorFileType: '请使用 JPG 或 PNG 图片。',
      errorFileSize: '图片超过 10 MB。', errorNetwork: '网络错误，请检查设置中的服务器地址。',
      errorServer: '服务器无法处理这张图片。', errorNoItems: '未识别到垃圾物品，请换一张更清晰的照片。',
      noResults: '暂无结果', scannedOn: '扫描时间', questionAsked: '问题', deleteScan: '删除扫描',
      languageName: '中文', offlineHistory: '正在显示缓存记录——无法连接服务器。',
      selectCategory: '选择正确类别', itemsFound: '件物品', itemFound: '件物品',
      tapToView: '点击卡片查看完整结果。', resultFor: '识别结果',
    },
    ms: {
      navClassify: 'Klasifikasi', navHistory: 'Sejarah', navInsights: 'Statistik',
      navHome: 'Utama', navSettings: 'Tetapan',
      eyebrow: 'Sistem 3 tong Singapura',
      heroTitle1: 'Kenali tong anda,', heroTitle2: 'serta-merta.',
      heroLede: 'Ambil gambar apa sahaja yang anda hendak buang. EcoRight mengenal pasti item, menunjukkan tong yang betul dan menerangkan sebabnya — dalam bahasa Inggeris, Cina, Melayu atau Tamil.',
      point1: 'Boleh dikitar semula · Tidak boleh dikitar · Sisa taman · Sisa khas',
      point2: 'Empat bahasa', point3: 'Berfungsi pada mana-mana telefon',
      cardTitle: 'Klasifikasikan item sisa', cardHint: 'JPG / PNG · sehingga 10 MB',
      dropTitle: 'Ambil gambar atau lepaskan imej', dropSub: 'Kami akan tentukan tong yang betul.',
      takePhoto: 'Ambil gambar', chooseAlbum: 'Pilih imej',
      questionLabel: 'Ada soalan khusus?', optional: 'pilihan',
      questionPlaceholder: 'cth. Bolehkah kotak piza ini dikitar semula?',
      analyze: 'Analisis sisa', analyzing: 'Menganalisis…',
      consentNote: 'Foto dihantar ke pelayan kami dan pembekal AI untuk mengenal pasti item. Pilih untuk membantu menambah baik EcoRight.',
      loadingTitle: 'Sedang meneliti item anda…', loadingSub: 'Menyemak peraturan kitar semula Singapura. Biasanya mengambil beberapa saat.',
      resultsTitle: 'Apa yang perlu dilakukan', newScan: 'Imbasan baharu',
      statTime: 'Masa pemprosesan', statConfidence: 'Purata keyakinan', statItems: 'Item ditemui',
      followupTitle: 'Masih tidak pasti?', followupSub: 'Tanya soalan susulan tentang item ini. Kami akan semak semula foto bersama soalan anda.',
      followupPlaceholder: 'cth. Bagaimana jika ia berlumur makanan?', ask: 'Tanya',
      howTitle: 'Tiga saat untuk tong yang betul', howSub: 'Tiada pendaftaran. Tiada tekaan. Jawapan yang jelas.',
      step1Title: 'Ambil atau muat naik', step1Text: 'Halakan kamera pada item, atau pilih foto daripada galeri.',
      step2Title: 'Biarkan EcoRight meneliti', step2Text: 'Model penglihatan kami mengenal pasti setiap item dan menyemaknya dengan peraturan Singapura.',
      step3Title: 'Dapatkan tong dan sebabnya', step3Text: 'Lihat tong, sebab, dan arahan penyediaan — seperti membilas atau memampatkan.',
      historyTitle: 'Sejarah imbasan anda', historyLede: 'Setiap klasifikasi disimpan di sini bersama foto dan hasilnya, supaya anda boleh menyemak semula sebelum hari pembuangan.',
      searchPlaceholder: 'Cari item atau soalan…', filterAll: 'Semua kategori',
      catRecyclable: 'Boleh dikitar semula', catNonRecyclable: 'Tidak boleh dikitar', catGarden: 'Sisa taman', catSpecial: 'Sisa khas',
      refresh: 'Muat semula', clearAll: 'Kosongkan',
      emptyHistoryTitle: 'Belum ada imbasan', emptyHistoryText: 'Klasifikasikan item pertama anda dan ia akan muncul di sini.', startScanning: 'Mula mengimbas',
      insightsTitle: 'Sisa anda, dalam angka', insightsLede: 'Gambaran pantas tentang apa yang anda buang dan berapa banyak boleh dikitar semula.',
      statTotal: 'Jumlah imbasan', statRecyclable: 'Boleh dikitar', statConfidence2: 'Purata keyakinan', acrossAllScans: 'semua imbasan',
      statWeek: 'Minggu ini', scans: 'imbasan', categoryMix: 'Campuran kategori', categoryMixHint: 'mengikut bilangan item',
      items: 'item', item: 'item', topItems: 'Item paling kerap diimbas', topItemsHint: '6 teratas', noDataYet: 'Tiada data lagi — imbas sesuatu dahulu.',
      weeklyActivity: '7 hari lepas', weeklyHint: 'imbasan sehari',
      settingsTitle: 'Tetapan', serverTitle: 'Pelayan', serverDesc: 'API EcoRight yang digunakan aplikasi ini.', test: 'Uji',
      languageTitle: 'Bahasa', languageDesc: 'Bahasa jawapan dan antara muka.',
      appearanceTitle: 'Penampilan', darkMode: 'Mod gelap', darkModeDesc: 'Ikut sistem anda secara lalai.',
      privacyTitle: 'Privasi & data', consentTitle: 'Bantu tambah baik EcoRight',
      consentDesc: 'Simpan foto, hasil dan soalan untuk menambah baik model. Pengecaman sentiasa menghantar foto ke pelayan kami dan pembekal AI; ini mengawal penggunaan latihan. Imbasan kekal dalam sejarah sehingga dipadamkan.',
      privacyNote: 'Dimatikan: imbasan masih diklasifikasikan, tetapi tiada yang disimpan untuk latihan. Anda boleh memadam mana-mana imbasan daripada sejarah anda.',
      privacyPolicyLink: 'Baca dasar privasi',
      clearLocal: 'Kosongkan data setempat',
      aboutTitle: 'Perihal', aboutText: 'EcoRight membantu isi rumah Singapura mengasingkan sisa ke tong kitar semula biru, tong sisa am, tong sisa taman, atau pusat pengumpulan khas.',
      version: 'Versi',
      binLabel: 'Tong', whyLabel: 'Sebab', howLabel: 'Sebelum dibuang', confidence: 'Keyakinan',
      wasThisRight: 'Betulkah ini?', yes: 'Ya', no: 'Tidak', correct: 'Betulkan',
      correctionTitle: 'Apakah jawapan yang betul?', correctionNote: 'Tambah nota (pilihan)',
      submit: 'Hantar', cancel: 'Batal', delete: 'Padam', confirmDelete: 'Padam imbasan ini? Foto dan datanya akan dibuang.',
      confirmClear: 'Kosongkan semua imbasan? Setiap foto dan datanya akan dibuang dari pelayan.',
      feedbackThanks: 'Terima kasih — itu membantu.', correctionThanks: 'Terima kasih, pembetulan anda direkodkan.',
      deleted: 'Imbasan dipadam.', cleared: 'Semua imbasan dikosongkan.', historyCleared: 'Sejarah setempat dikosongkan.',
      serverOk: 'Bersambung — API sihat.', serverFail: 'Tidak dapat menghubungi API.', configSaved: 'Tetapan disimpan.',
      errorNoImage: 'Pilih foto dahulu.', errorFileType: 'Sila guna imej JPG atau PNG.',
      errorFileSize: 'Imej itu melebihi 10 MB.', errorNetwork: 'Ralat rangkaian. Semak alamat pelayan dalam Tetapan.',
      errorServer: 'Pelayan tidak dapat memproses imej ini.', errorNoItems: 'Tiada item sisa dikenal pasti. Cuba foto yang lebih jelas.',
      noResults: 'Tiada hasil', scannedOn: 'Diimbas', questionAsked: 'Soalan', deleteScan: 'Padam imbasan',
      languageName: 'Bahasa Melayu', offlineHistory: 'Menunjukkan sejarah cache — pelayan tidak dapat dihubungi.',
      selectCategory: 'Pilih kategori yang betul', itemsFound: 'item ditemui', itemFound: 'item ditemui',
      tapToView: 'Ketik kad untuk melihat hasil penuh.', resultFor: 'Hasil untuk',
    },
    ta: {
      navClassify: 'வகைப்படுத்து', navHistory: 'வரலாறு', navInsights: 'புள்ளிவிவரம்',
      navHome: 'முகப்பு', navSettings: 'அமைப்புகள்',
      eyebrow: 'சிங்கப்பூர் 3-கலம் அமைப்பு',
      heroTitle1: 'உங்கள் கலத்தை அறியுங்கள்,', heroTitle2: 'உடனடியாக.',
      heroLede: 'நீங்கள் தூக்கி எறியப் போகும் எதையும் புகைப்படமாக எடுங்கள். EcoRight பொருளை அடையாளம் கண்டு, சரியான கலத்தைக் கூறி, காரணத்தையும் விளக்கும் — ஆங்கிலம், சீனம், மலாய் அல்லது தமிழில்.',
      point1: 'மறுசுழற்சி · மறுசுழற்சி செய்ய முடியாதது · தோட்டக் கழிவு · சிறப்புக் கழிவு',
      point2: 'நான்கு மொழிகள்', point3: 'எந்த ஃபோனிலும் இயங்கும்',
      cardTitle: 'ஒரு கழிவுப் பொருளை வகைப்படுத்துங்கள்', cardHint: 'JPG / PNG · 10 MB வரை',
      dropTitle: 'புகைப்படம் எடுங்கள் அல்லது படத்தை இழுத்து விடுங்கள்', dropSub: 'எந்தக் கலம் என்பதை நாங்கள் கண்டறிவோம்.',
      takePhoto: 'புகைப்படம் எடு', chooseAlbum: 'படத்தைத் தேர்ந்தெடு',
      questionLabel: 'குறிப்பாக அறிய வேண்டியது ஏதேனும்?', optional: 'விருப்பம்',
      questionPlaceholder: 'எ.கா. இந்த பீட்சா பெட்டியை மறுசுழற்சி செய்யலாமா?',
      analyze: 'கழிவை பகுப்பாய்வு செய்', analyzing: 'பகுப்பாய்வு செய்கிறது…',
      consentNote: 'பொருளை அடையாளம் காண புகைப்படம் எங்கள் சேவையகம் மற்றும் AI வழங்குநருக்கு அனுப்பப்படும். EcoRight-ஐ மேம்படுத்த உதவத் தேர்ந்தெடுக்கலாம்.',
      loadingTitle: 'உங்கள் பொருளைப் பார்க்கிறது…', loadingSub: 'சிங்கப்பூர் மறுசுழற்சி விதிகளைச் சரிபார்க்கிறது. பொதுவாக சில வினாடிகள் ஆகும்.',
      resultsTitle: 'என்ன செய்ய வேண்டும்', newScan: 'புதிய ஸ்கேன்',
      statTime: 'செயலாக்க நேரம்', statConfidence: 'சராசரி நம்பிக்கை', statItems: 'பொருட்கள் கண்டறியப்பட்டன',
      followupTitle: 'இன்னும் உறுதியாக இல்லையா?', followupSub: 'இந்தப் பொருள் பற்றி தொடர் கேள்வி கேளுங்கள். உங்கள் கேள்வியுடன் புகைப்படத்தை மீண்டும் பரிசோதிப்போம்.',
      followupPlaceholder: 'எ.கா. உணவு படிந்திருந்தால் என்ன?', ask: 'கேள்',
      howTitle: 'சரியான கலத்திற்கு மூன்று வினாடிகள்', howSub: 'பதிவு தேவையில்லை. ஊகம் தேவையில்லை. தெளிவான பதில்.',
      step1Title: 'படம் எடுக்கவும் அல்லது பதிவேற்றவும்', step1Text: 'பொருளை நோக்கி கேமராவைக் காட்டுங்கள், அல்லது கேலரியிலிருந்து புகைப்படத்தைத் தேர்ந்தெடுங்கள்.',
      step2Title: 'EcoRight பார்க்கட்டும்', step2Text: 'எங்கள் பார்வை மாதிரி ஒவ்வொரு பொருளையும் அடையாளம் கண்டு சிங்கப்பூர் விதிகளுடன் ஒப்பிடுகிறது.',
      step3Title: 'கலத்தையும் காரணத்தையும் அறியுங்கள்', step3Text: 'கலம், காரணம், கழுவுதல் அல்லது தட்டையாக்குதல் போன்ற முன்னேற்பாடு வழிமுறைகளைப் பாருங்கள்.',
      historyTitle: 'உங்கள் ஸ்கேன் வரலாறு', historyLede: 'ஒவ்வொரு வகைப்படுத்தலும் அதன் புகைப்படம் மற்றும் முடிவுடன் இங்கே சேமிக்கப்படுகிறது.',
      searchPlaceholder: 'பொருட்கள் அல்லது கேள்விகளைத் தேடுங்கள்…', filterAll: 'அனைத்து வகைகள்',
      catRecyclable: 'மறுசுழற்சி செய்யக்கூடியது', catNonRecyclable: 'மறுசுழற்சி செய்ய முடியாதது', catGarden: 'தோட்டக் கழிவு', catSpecial: 'சிறப்புக் கழிவு',
      refresh: 'புதுப்பி', clearAll: 'அழி',
      emptyHistoryTitle: 'இன்னும் ஸ்கேன் இல்லை', emptyHistoryText: 'உங்கள் முதல் பொருளை வகைப்படுத்துங்கள், அது இங்கே தோன்றும்.', startScanning: 'ஸ்கேன் செய்யத் தொடங்கு',
      insightsTitle: 'உங்கள் கழிவு, எண்களில்', insightsLede: 'நீங்கள் என்ன தூக்கி எறிகிறீர்கள், எவ்வளவு மறுசுழற்சி செய்யலாம் என்பதற்கான விரைவான பார்வை.',
      statTotal: 'மொத்த ஸ்கேன்கள்', statRecyclable: 'மறுசுழற்சி', statConfidence2: 'சராசரி நம்பிக்கை', acrossAllScans: 'அனைத்து ஸ்கேன்களிலும்',
      statWeek: 'இந்த வாரம்', scans: 'ஸ்கேன்கள்', categoryMix: 'வகை கலவை', categoryMixHint: 'பொருள் எண்ணிக்கையின்படி',
      items: 'பொருட்கள்', item: 'பொருள்', topItems: 'அதிகம் ஸ்கேன் செய்யப்பட்ட பொருட்கள்', topItemsHint: 'முதல் 6', noDataYet: 'இன்னும் தரவு இல்லை — முதலில் ஏதாவது ஸ்கேன் செய்யுங்கள்.',
      weeklyActivity: 'கடந்த 7 நாட்கள்', weeklyHint: 'நாளுக்கு ஸ்கேன்கள்',
      settingsTitle: 'அமைப்புகள்', serverTitle: 'சேவையகம்', serverDesc: 'இந்தப் பயன்பாடு பேசும் EcoRight API.', test: 'சோதி',
      languageTitle: 'மொழி', languageDesc: 'பதில்கள் மற்றும் இடைமுக மொழி.',
      appearanceTitle: 'தோற்றம்', darkMode: 'இருண்ட பயன்முறை', darkModeDesc: 'இயல்பாக உங்கள் சிஸ்டத்தைப் பின்பற்றும்.',
      privacyTitle: 'தனியுரிமை & தரவு', consentTitle: 'EcoRight-ஐ மேம்படுத்த உதவுங்கள்',
      consentDesc: 'மாதிரியை மேம்படுத்த புகைப்படங்கள், முடிவுகள், கேள்விகளைச் சேமிக்கும். வகைப்படுத்தல் எப்போதும் புகைப்படத்தை எங்கள் சேவையகம் மற்றும் AI வழங்குநருக்கு அனுப்பும்; இது பயிற்சிப் பயன்பாட்டைக் கட்டுப்படுத்தும். நீக்கும் வரை ஸ்கேன்கள் வரலாற்றில் இருக்கும்.',
      privacyNote: 'அணைக்கப்பட்டால்: ஸ்கேன்கள் இன்னும் வகைப்படுத்தப்படும், ஆனால் பயிற்சிக்கு எதுவும் சேமிக்கப்படாது. வரலாற்றில் எந்த ஸ்கேனையும் நீக்கலாம்.',
      privacyPolicyLink: 'தனியுரிமைக் கொள்கையைப் படிக்க',
      clearLocal: 'உள்ளூர் தரவை அழி',
      aboutTitle: 'பற்றி', aboutText: 'EcoRight சிங்கப்பூர் வீடுகள் கழிவுகளை நீல மறுசுழற்சிக் கலம், பொது கழிவுக் கலம், தோட்டக் கழிவுக் கலம் அல்லது சிறப்பு சேகரிப்பு இடங்களில் பிரிக்க உதவுகிறது.',
      version: 'பதிப்பு',
      binLabel: 'கலம்', whyLabel: 'ஏன்', howLabel: 'போடும் முன்', confidence: 'நம்பிக்கை',
      wasThisRight: 'இது சரியா?', yes: 'ஆம்', no: 'இல்லை', correct: 'திருத்து',
      correctionTitle: 'சரியான பதில் என்ன?', correctionNote: 'குறிப்பு சேர்க்கவும் (விருப்பம்)',
      submit: 'சமர்ப்பி', cancel: 'ரத்து', delete: 'நீக்கு', confirmDelete: 'இந்த ஸ்கேனை நீக்கவா? புகைப்படமும் தரவும் அகற்றப்படும்.',
      confirmClear: 'அனைத்து ஸ்கேன்களையும் அழிக்கவா? ஒவ்வொரு புகைப்படமும் தரவும் சேவையகத்திலிருந்து அகற்றப்படும்.',
      feedbackThanks: 'நன்றி — அது உதவுகிறது.', correctionThanks: 'நன்றி, உங்கள் திருத்தம் பதிவு செய்யப்பட்டது.',
      deleted: 'ஸ்கேன் நீக்கப்பட்டது.', cleared: 'அனைத்து ஸ்கேன்களும் அழிக்கப்பட்டன.', historyCleared: 'உள்ளூர் வரலாறு அழிக்கப்பட்டது.',
      serverOk: 'இணைக்கப்பட்டது — API நலமாக உள்ளது.', serverFail: 'API-ஐ அணுக முடியவில்லை.', configSaved: 'அமைப்புகள் சேமிக்கப்பட்டன.',
      errorNoImage: 'முதலில் ஒரு புகைப்படத்தைத் தேர்ந்தெடுங்கள்.', errorFileType: 'JPG அல்லது PNG படத்தைப் பயன்படுத்துங்கள்.',
      errorFileSize: 'அந்தப் படம் 10 MB-க்கு மேல் உள்ளது.', errorNetwork: 'நெட்வொர்க் பிழை. அமைப்புகளில் சேவையக முகவரியைச் சரிபார்க்கவும்.',
      errorServer: 'சேவையகம் இந்தப் படத்தைச் செயலாக்க முடியவில்லை.', errorNoItems: 'கழிவுப் பொருள் எதுவும் அடையாளம் காணப்படவில்லை. தெளிவான படத்தை முயற்சிக்கவும்.',
      noResults: 'முடிவுகள் இல்லை', scannedOn: 'ஸ்கேன் செய்யப்பட்டது', questionAsked: 'கேள்வி', deleteScan: 'ஸ்கேனை நீக்கு',
      languageName: 'தமிழ்', offlineHistory: 'சேமிக்கப்பட்ட வரலாறு காட்டப்படுகிறது — சேவையகம் அணுக முடியவில்லை.',
      selectCategory: 'சரியான வகையைத் தேர்ந்தெடுங்கள்', itemsFound: 'பொருட்கள் கண்டறியப்பட்டன', itemFound: 'பொருள் கண்டறியப்பட்டது',
      tapToView: 'முழு முடிவைப் பார்க்க அட்டையைத் தட்டுங்கள்.', resultFor: 'முடிவு',
    },
  };

  /** Languages the app speaks, in switcher order. */
  const LANGS = [
    { code: 'en', short: 'EN', html: 'en' },
    { code: 'zh', short: '中文', html: 'zh-CN' },
    { code: 'ms', short: 'BM', html: 'ms' },
    { code: 'ta', short: 'தமிழ்', html: 'ta' },
  ];
  const LANG_CODES = LANGS.map((l) => l.code);

  const t = (key) => (I18N[state.lang] && I18N[state.lang][key]) || I18N.en[key] || key;

  /* ---------------- storage ---------------- */

  function loadSettings() {
    let saved = {};
    try { saved = JSON.parse(localStorage.getItem(STORAGE.settings) || '{}'); } catch { /* ignore */ }

    state.lang = LANG_CODES.includes(saved.lang) ? saved.lang : 'en';
    state.theme = ['light', 'dark', 'system'].includes(saved.theme) ? saved.theme : 'system';
    try { state.apiBase = normalizeApiBase(saved.apiBase || defaultApiBase()); }
    catch { state.apiBase = normalizeApiBase(defaultApiBase()); }
    // Opt-in: only an explicit `true` enables training use. An older build may
    // have persisted the previous opt-out default; treat anything else as off.
    state.consent = saved.consent === true;

    state.sessionId = sessionForApi(state.apiBase, true);
    // The v1 cache was global; drop it so records cached under another
    // session cannot reappear after this upgrade.
    try { localStorage.removeItem(STORAGE.legacyHistory); } catch { /* ignore */ }
  }

  function saveSettings() {
    localStorage.setItem(STORAGE.settings, JSON.stringify({
      lang: state.lang,
      theme: state.theme,
      apiBase: state.apiBase,
      consent: state.consent,
    }));
  }

  function defaultApiBase() {
    const { protocol, hostname, port } = window.location;
    // nginx marks its HTML as same-origin; the native Python static server
    // leaves it in direct mode. Both use :8086, so the port cannot tell us
    // whether a consumer API proxy is available (including custom web ports).
    const apiMode = document.querySelector('meta[name="ecoright-api-mode"]')?.content;
    if (apiMode === 'same-origin' || protocol === 'https:') return window.location.origin;
    if (port === '3006') return window.location.origin;
    if (!hostname || hostname === 'localhost' || hostname === '127.0.0.1') {
      return 'http://localhost:3006';
    }
    return `${protocol}//${hostname}:3006`;
  }

  function newSessionId() {
    if (window.crypto && crypto.randomUUID) return crypto.randomUUID();
    return 'sess-' + Date.now().toString(36) + '-' + Math.random().toString(36).slice(2, 10);
  }

  /* ---------------- helpers ---------------- */

  function escapeHtml(value) {
    return String(value == null ? '' : value)
      .replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;')
      .replace(/"/g, '&quot;').replace(/'/g, '&#39;');
  }

  function assetUrl(path) {
    if (!path) return '';
    if (/^https?:\/\//i.test(path)) return path;
    return state.apiBase + (path.startsWith('/') ? path : '/' + path);
  }

  function toast(message) {
    const el = $('#toast');
    el.textContent = message;
    el.classList.add('show');
    clearTimeout(toast._timer);
    toast._timer = setTimeout(() => el.classList.remove('show'), 3200);
  }

  /** BCP-47 locales used for dates and numbers. */
  const LOCALE = { en: 'en-SG', zh: 'zh-SG', ms: 'ms', ta: 'ta' };
  /** Locales for the Web Speech API; Tamil/Malay use the closest regional voice. */
  const SPEECH_LANG = { en: 'en-SG', zh: 'zh-CN', ms: 'ms-MY', ta: 'ta-IN' };
  const langLocale = () => LOCALE[state.lang] || 'en-SG';

  function formatDate(value) {
    const date = value ? new Date(value) : new Date();
    if (Number.isNaN(date.getTime())) return '';
    return date.toLocaleString(langLocale(), {
      day: 'numeric', month: 'short', hour: '2-digit', minute: '2-digit',
    });
  }

  function categoryMeta(category) {
    const raw = String(category || '').toLowerCase();
    if (raw.includes('non') || raw.includes('不可回收')) {
      return {
        key: 'non-recyclable', css: 'var(--non-recyclable)', soft: 'var(--non-recyclable-soft)',
        en: 'Non-recyclable', zh: '不可回收物', ms: 'Tidak boleh dikitar', ta: 'மறுசுழற்சி செய்ய முடியாதது',
      };
    }
    if (raw.includes('recycl') || raw.includes('可回收')) {
      return {
        key: 'recyclable', css: 'var(--recyclable)', soft: 'var(--recyclable-soft)',
        en: 'Recyclable', zh: '可回收物', ms: 'Boleh dikitar semula', ta: 'மறுசுழற்சி செய்யக்கூடியது',
      };
    }
    if (raw.includes('garden') || raw.includes('花园')) {
      return {
        key: 'garden', css: 'var(--garden)', soft: 'var(--garden-soft)',
        en: 'Garden waste', zh: '花园垃圾', ms: 'Sisa taman', ta: 'தோட்டக் கழிவு',
      };
    }
    if (raw.includes('special') || raw.includes('特殊')) {
      return {
        key: 'special', css: 'var(--special)', soft: 'var(--special-soft)',
        en: 'Special waste', zh: '特殊垃圾', ms: 'Sisa khas', ta: 'சிறப்புக் கழிவு',
      };
    }
    return {
      key: 'unknown', css: 'var(--brand)', soft: 'var(--brand-soft)',
      en: 'Unknown', zh: '未知', ms: 'Tidak diketahui', ta: 'தெரியவில்லை',
    };
  }

  function categoryLabel(category) {
    const meta = categoryMeta(category);
    return meta[state.lang] || meta.en;
  }

  /** Suffix of the localized variant for each non-English language. */
  const LANG_SUFFIX = { zh: '_zh', ms: '_ms', ta: '_ta' };

  /**
   * Pick the field for the current language, falling back to English when the
   * model did not return that translation (older records only have en + zh).
   */
  function localized(item, base) {
    const suffix = LANG_SUFFIX[state.lang];
    const value = suffix ? item[base + suffix] : '';
    return value || item[base];
  }

  function itemName(item) { return localized(item, 'item'); }
  function itemReason(item) { return localized(item, 'reason'); }
  function itemInstructions(item) { return localized(item, 'instructions'); }

  /* ---------------- API ---------------- */

  function apiHeaders(extra = {}) {
    return {
      'X-Session-Id': state.sessionId,
      'X-Platform': 'web',
      'X-App-Version': VERSION,
      'X-Training-Consent': state.consent ? 'true' : 'false',
      ...extra,
    };
  }

  async function api(path, options = {}, timeoutMs = 30000) {
    const scope = requestScope();
    // Without a deadline an unreachable host leaves the loading panel spinning
    // forever, because a stalled TCP connect can outlast anyone's patience.
    const controller = new AbortController();
    const timer = setTimeout(() => controller.abort(), timeoutMs);
    let response;
    try {
      response = await fetch(state.apiBase + path, {
        ...options,
        signal: controller.signal,
        headers: apiHeaders(options.headers || {}),
      });
    } catch (error) {
      const reason = error && error.name === 'AbortError' ? 'timeout' : 'network';
      console.error('API request failed:', reason, state.apiBase + path, error);
      throw new Error(`${t('errorNetwork')} (${state.apiBase})`);
    } finally {
      clearTimeout(timer);
    }
    if (!isCurrentScope(scope)) throw new Error('API instance changed');
    if (!response.ok) {
      let detail = '';
      try {
        const data = await response.json();
        detail = data.error || data.message || '';
      } catch { /* ignore */ }
      throw new Error(detail || `HTTP ${response.status}`);
    }
    return response;
  }

  async function apiJson(path, options = {}) {
    const response = await api(path, options);
    return response.json();
  }

  /* ---------------- theme & language ---------------- */

  function applyTheme() {
    const systemDark = window.matchMedia('(prefers-color-scheme: dark)').matches;
    const dark = state.theme === 'dark' || (state.theme === 'system' && systemDark);
    document.documentElement.dataset.theme = dark ? 'dark' : 'light';
    const icon = $('#themeIcon use');
    if (icon) icon.setAttribute('href', dark ? '#i-sun' : '#i-moon');
    const toggle = $('#darkToggle');
    if (toggle) toggle.checked = dark;
    const meta = document.querySelector('meta[name="theme-color"]');
    if (meta) meta.setAttribute('content', dark ? '#0a1311' : '#0f766e');
  }

  function setTheme(theme) {
    state.theme = theme;
    saveSettings();
    applyTheme();
  }

  function applyLanguage() {
    const current = LANGS.find((l) => l.code === state.lang) || LANGS[0];
    document.documentElement.lang = current.html;
    $$('[data-i18n]').forEach((el) => { el.textContent = t(el.dataset.i18n); });
    $$('[data-i18n-placeholder]').forEach((el) => { el.placeholder = t(el.dataset.i18nPlaceholder); });
    $$('.lang-btn').forEach((btn) => {
      btn.classList.toggle('active', btn.dataset.lang === state.lang);
    });
    $('#analyzeBtn span').textContent = t('analyze');
    if (state.currentResponse) renderResults(state.currentResponse);
    renderHistory();
    renderInsights();
    saveSettings();
  }

  function setLanguage(lang) {
    if (!LANG_CODES.includes(lang)) return;
    state.lang = lang;
    applyLanguage();
  }

  /* ---------------- navigation ---------------- */

  function navigate(view) {
    if (!['home', 'history', 'insights'].includes(view)) view = 'home';
    state.view = view;
    $$('.view').forEach((el) => { el.hidden = el.id !== `view-${view}`; });
    $$('[data-nav]').forEach((el) => {
      if (el.classList.contains('brand')) return;
      if (el.dataset.nav === view) el.setAttribute('aria-current', 'page');
      else el.removeAttribute('aria-current');
    });
    if (view === 'history') loadHistory();
    if (view === 'insights') loadHistory().then(renderInsights);
    window.scrollTo({ top: 0, behavior: 'smooth' });
    if (window.location.hash !== `#${view}`) {
      history.replaceState(null, '', `#${view}`);
    }
  }

  /* ---------------- settings sheet ---------------- */

  function openSettings() {
    $('#apiBaseInput').value = state.apiBase;
    $('#consentToggle').checked = state.consent;
    $('#darkToggle').checked = document.documentElement.dataset.theme === 'dark';
    $('#serverStatus').textContent = '';
    $('#sheetBackdrop').classList.add('open');
    $('#settingsSheet').classList.add('open');
    $('#settingsSheet').setAttribute('aria-hidden', 'false');
    document.body.classList.add('no-scroll');
  }

  function closeSettings() {
    $('#sheetBackdrop').classList.remove('open');
    $('#settingsSheet').classList.remove('open');
    $('#settingsSheet').setAttribute('aria-hidden', 'true');
    document.body.classList.remove('no-scroll');
  }

  async function testServer() {
    const input = $('#apiBaseInput').value.trim().replace(/\/+$/, '');
    if (!input) return;
    const status = $('#serverStatus');
    status.textContent = '…';
    status.style.color = 'var(--muted)';
    try {
      const response = await fetch(input + '/health');
      if (!response.ok) throw new Error('bad status');
      status.textContent = t('serverOk');
      status.style.color = 'var(--brand)';
    } catch {
      status.textContent = t('serverFail');
      status.style.color = 'var(--danger)';
    }
  }

  function saveApiBase() {
    let value;
    try { value = normalizeApiBase($('#apiBaseInput').value); }
    catch { toast(t('serverFail')); return; }
    if (value !== state.apiBase) {
      state.generation += 1;
      state.apiBase = value;
      state.sessionId = sessionForApi(value);
      state.history = [];
      resetImage();
      closeDetail();
      $('#detailBody').innerHTML = '';
      $('#resultList').innerHTML = '';
      $('#loadingPanel').hidden = true;
      $('#analyzeBtn span').textContent = t('analyze');
      for (const selector of ['#question', '#followupInput', '#historySearch', '#historyFilter', '#fileInput', '#cameraInput']) {
        $(selector).value = '';
      }
      if (state.recognition) state.recognition.abort();
      renderHistory();
      renderInsights();
      loadHistory(true);
    }
    $('#apiBaseInput').value = value;
    saveSettings();
    toast(t('configSaved'));
  }

  /* ---------------- image handling ---------------- */

  function resetImage() {
    if (state.previewUrl) URL.revokeObjectURL(state.previewUrl);
    state.selectedFile = null;
    state.previewUrl = null;
    state.currentResponse = null;
    $('#previewWrap').hidden = true;
    $('#previewImage').removeAttribute('src');
    $('#dropzone').hidden = false;
    $('#resultsSection').hidden = true;
    $('#analyzeBtn').disabled = true;
  }

  async function handleFile(file) {
    if (!file) return;
    if (!file.type.startsWith('image/')) {
      toast(t('errorFileType'));
      return;
    }
    if (file.size > 10 * 1024 * 1024) {
      toast(t('errorFileSize'));
      return;
    }

    state.selectedFile = file;
    if (state.previewUrl) URL.revokeObjectURL(state.previewUrl);
    state.previewUrl = URL.createObjectURL(file);
    $('#previewImage').src = state.previewUrl;
    $('#previewWrap').hidden = false;
    $('#dropzone').hidden = true;
    $('#analyzeBtn').disabled = false;
    $('#resultsSection').hidden = true;
    $('#previewBadge').textContent = file.name.length > 28 ? file.name.slice(0, 25) + '…' : file.name;
  }

  /** Resolve with `fallback` if `promise` has not settled within `ms`. */
  function withTimeout(promise, ms, fallback) {
    return Promise.race([
      promise,
      new Promise((resolve) => setTimeout(() => resolve(fallback), ms)),
    ]);
  }

  async function compressImage(file, maxDim = 1600, quality = 0.85) {
    if (!window.createImageBitmap) return file;
    let bitmap;
    // Decoding a very large photo can take seconds, and some Safari versions
    // never settle at all. The original file still uploads, so fall back.
    try { bitmap = await withTimeout(createImageBitmap(file), 8000, null); } catch { return file; }
    if (!bitmap) return file;

    const scale = Math.min(1, maxDim / Math.max(bitmap.width, bitmap.height));
    if (scale === 1 && file.size < 1.5 * 1024 * 1024) {
      bitmap.close && bitmap.close();
      return file;
    }

    const canvas = document.createElement('canvas');
    canvas.width = Math.max(1, Math.round(bitmap.width * scale));
    canvas.height = Math.max(1, Math.round(bitmap.height * scale));
    const ctx = canvas.getContext('2d');
    ctx.drawImage(bitmap, 0, 0, canvas.width, canvas.height);
    bitmap.close && bitmap.close();

    const blob = await new Promise((resolve) => canvas.toBlob(resolve, 'image/jpeg', quality));
    if (!blob) return file;
    const name = (file.name || 'photo').replace(/\.\w+$/, '') + '.jpg';
    return new File([blob], name, { type: 'image/jpeg' });
  }

  /* ---------------- classify ---------------- */

  async function analyze(questionOverride) {
    if (!state.selectedFile) {
      toast(t('errorNoImage'));
      return;
    }

    const scope = requestScope();
    const question = (questionOverride != null ? questionOverride : $('#question').value).trim();
    $('#analyzeBtn').disabled = true;
    const label = $('#analyzeBtn span');
    const originalLabel = label.textContent;
    label.textContent = t('analyzing');
    $('#loadingPanel').hidden = false;
    $('#resultsSection').hidden = true;

    try {
      const file = await compressImage(state.selectedFile);
      if (!isCurrentScope(scope)) return;
      const form = new FormData();
      form.append('image', file, file.name || 'photo.jpg');
      if (question) form.append('text', question);
      form.append('session_id', state.sessionId);
      form.append('platform', 'web');
      form.append('app_version', VERSION);
      form.append('consent', state.consent ? 'true' : 'false');

      const response = await api(`/api/classify?lang=${state.lang}`, {
        method: 'POST',
        body: form,
      }, 90000);
      const data = await response.json();
      if (!isCurrentScope(scope)) return;

      if (!data.success) {
        throw new Error(data.message || t('errorServer'));
      }
      if (!data.results || data.results.length === 0) {
        toast(t('errorNoItems'));
      }

      state.currentResponse = data;
      renderResults(data);
      $('#resultsSection').hidden = false;
      $('#resultsSection').scrollIntoView({ behavior: 'smooth', block: 'start' });

      logConversation(data, question);
      track('event', 'classify_success');
      loadHistory(true);
    } catch (error) {
      if (!isCurrentScope(scope)) return;
      console.error('Classification failed:', error);
      track('event', 'classify_error');
      const message = /fetch|network/i.test(String(error.message))
        ? t('errorNetwork')
        : (error.message || t('errorServer'));
      toast(message);
    } finally {
      if (isCurrentScope(scope)) {
        $('#loadingPanel').hidden = true;
        $('#analyzeBtn').disabled = !state.selectedFile;
        label.textContent = originalLabel || t('analyze');
      }
    }
  }

  /* ---------------- anonymous usage stats ---------------- */

  // First-party and best-effort: no cookies, no third party, and a failure to
  // record never affects the scan the user asked for.
  function track(kind, name) {
    try {
      fetch(`${state.apiBase}/api/events`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        keepalive: true,
        body: JSON.stringify({
          kind: kind,
          name: name || null,
          path: location.pathname,
          referrer: document.referrer,
          lang: state.lang,
          platform: 'web',
          app_version: VERSION,
          session_id: state.sessionId,
        }),
      }).catch(() => { /* stats are best-effort */ });
    } catch { /* ignore */ }
  }

  function answerSummary(data) {
    if (!data.results || data.results.length === 0) return '';
    const first = data.results[0];
    const name = itemName(first);
    const category = categoryLabel(first.category);
    const reason = itemReason(first);
    return `${name}: ${category}. ${reason}`;
  }

  function logConversation(data, question) {
    const recordId = data.record_id;
    const sessionId = data.session_id || state.sessionId;
    const base = {
      session_id: sessionId,
      record_id: recordId,
      language: state.lang,
      platform: 'web',
    };
    const posts = [];
    if (question) {
      posts.push({ ...base, role: 'user', content: question });
    }
    const summary = answerSummary(data);
    if (summary) {
      posts.push({ ...base, role: 'assistant', content: summary });
    }
    posts.forEach((body) => {
      api('/api/conversation', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify(body),
      }).catch(() => { /* conversation logging is best-effort */ });
    });
  }

  /* ---------------- results rendering ---------------- */

  function renderResults(data) {
    const results = data.results || [];
    const total = results.length;
    const avg = total ? results.reduce((sum, r) => sum + (Number(r.confidence) || 0), 0) / total : 0;

    $('#statTime').textContent = data.processing_time_ms ? `${data.processing_time_ms} ms` : '—';
    $('#statConfidence').textContent = `${Math.round(avg * 100)}%`;
    $('#statItems').textContent = String(total);
    $('#resultsSubtitle').textContent = `${total} ${total === 1 ? t('itemFound') : t('itemsFound')} · ${formatDate()}`;

    const list = $('#resultList');
    if (!results.length) {
      list.innerHTML = `<div class="empty-state"><div class="empty-icon"><svg><use href="#i-info"/></svg></div><h3>${escapeHtml(t('noResults'))}</h3><p>${escapeHtml(t('errorNoItems'))}</p></div>`;
      return;
    }

    list.innerHTML = results.map((item, index) => resultCardHtml(item, index, data.record_id)).join('');
  }

  function resultCardHtml(item, index, recordId) {
    const meta = categoryMeta(item.category);
    const confidence = Math.max(0, Math.min(1, Number(item.confidence) || 0));
    const instructions = itemInstructions(item);
    const reason = itemReason(item);

    return `
      <article class="result-card" style="--cat:${meta.css};--cat-soft:${meta.soft}" data-index="${index}">
        <div class="result-top">
          <h3 class="result-name">${escapeHtml(itemName(item))}${state.lang !== 'en' && item.item ? `<small>${escapeHtml(item.item)}</small>` : ''}</h3>
          <span class="pill"><span class="dot"></span>${escapeHtml(categoryLabel(item.category))}</span>
        </div>
        <div class="bin-row">
          <span class="bin-chip"><span class="bin-swatch"></span>${escapeHtml(item.bin || categoryLabel(item.category))}</span>
          <div class="confidence">
            <div class="confidence-head"><span>${escapeHtml(t('confidence'))}</span><span>${Math.round(confidence * 100)}%</span></div>
            <div class="meter"><span style="width:${Math.round(confidence * 100)}%"></span></div>
          </div>
        </div>
        <div class="result-body">
          <p class="result-note"><strong>${escapeHtml(t('whyLabel'))}:</strong> ${escapeHtml(reason || '—')}</p>
          ${instructions ? `<div class="instructions"><strong>${escapeHtml(t('howLabel'))}:</strong> ${escapeHtml(instructions)}</div>` : ''}
        </div>
        <div class="feedback-row" data-record="${escapeHtml(recordId || '')}" data-item-index="${index}">
          <span class="feedback-q">${escapeHtml(t('wasThisRight'))}</span>
          <button class="chip-btn" data-feedback="up" data-index="${index}"><svg><use href="#i-check"/></svg>${escapeHtml(t('yes'))}</button>
          <button class="chip-btn" data-feedback="down" data-index="${index}"><svg><use href="#i-close"/></svg>${escapeHtml(t('no'))}</button>
          <button class="chip-btn" data-correct="${index}">${escapeHtml(t('correct'))}</button>
        </div>
        <div class="correction" data-correction="${index}" hidden style="margin-top:10px;padding:12px;border-radius:12px;background:var(--surface-2)">
          <div style="font-size:0.8rem;font-weight:700;margin-bottom:8px">${escapeHtml(t('correctionTitle'))}</div>
          <div style="display:grid;grid-template-columns:1fr 1.4fr auto;gap:8px;align-items:center">
            <select class="input" data-correction-category="${index}">
              <option value="Recyclable">${escapeHtml(t('catRecyclable'))}</option>
              <option value="Non-recyclable">${escapeHtml(t('catNonRecyclable'))}</option>
              <option value="Garden waste">${escapeHtml(t('catGarden'))}</option>
              <option value="Special waste">${escapeHtml(t('catSpecial'))}</option>
            </select>
            <input class="input" data-correction-note="${index}" placeholder="${escapeHtml(t('correctionNote'))}">
            <button class="btn btn-primary" data-correction-submit="${index}">${escapeHtml(t('submit'))}</button>
          </div>
        </div>
      </article>`;
  }

  function currentRecordId() {
    return state.currentResponse && state.currentResponse.record_id;
  }

  function sendFeedback(payload) {
    const scope = requestScope();
    return api('/api/feedback', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({
        session_id: state.sessionId,
        ...payload,
      }),
    }).then(() => isCurrentScope(scope)).catch((error) => {
      console.error('Feedback failed:', error);
      return false;
    });
  }

  function bindResultActions() {
    $('#resultList').addEventListener('click', async (event) => {
      const feedbackBtn = event.target.closest('[data-feedback]');
      if (feedbackBtn) {
        const recordId = currentRecordId();
        if (!recordId) return;
        const index = feedbackBtn.dataset.index;
        const rating = feedbackBtn.dataset.feedback;
        const row = feedbackBtn.closest('.feedback-row');
        $$('.chip-btn', row).forEach((b) => b.classList.remove('selected'));
        feedbackBtn.classList.add('selected');
        const ok = await sendFeedback({ record_id: recordId, rating, meta: { item_index: Number(index) } });
        if (ok) toast(t('feedbackThanks'));
        return;
      }

      const correctBtn = event.target.closest('[data-correct]');
      if (correctBtn) {
        const index = correctBtn.dataset.correct;
        const panel = $(`[data-correction="${index}"]`, $('#resultList'));
        if (panel) panel.hidden = !panel.hidden;
        return;
      }

      const submitBtn = event.target.closest('[data-correction-submit]');
      if (submitBtn) {
        const index = submitBtn.dataset.correctionSubmit;
        const recordId = currentRecordId();
        if (!recordId) return;
        const category = $(`[data-correction-category="${index}"]`, $('#resultList')).value;
        const note = $(`[data-correction-note="${index}"]`, $('#resultList')).value.trim();
        const ok = await sendFeedback({
          record_id: recordId,
          corrected_category: category,
          comment: note || null,
          meta: { item_index: Number(index) },
        });
        if (ok) {
          toast(t('correctionThanks'));
          $(`[data-correction="${index}"]`, $('#resultList')).hidden = true;
        }
      }
    });
  }

  /* ---------------- history ---------------- */

  function normalizeHistoryItem(item) {
    return {
      fileId: item.file_id,
      fileUrl: item.file_url,
      uploadedAt: item.uploaded_at,
      originalFilename: item.original_filename,
      fileSize: item.file_size,
      recordId: item.record_id || null,
      sessionId: item.session_id || null,
      textQuery: item.text_query || '',
      category: item.category || (item.results && item.results[0] ? item.results[0].category : ''),
      results: item.results || [],
    };
  }

  async function loadHistory(silent = false) {
    const scope = requestScope();
    try {
      const data = await apiJson('/api/history?limit=200');
      if (!isCurrentScope(scope)) return;
      state.history = (data.items || []).map(normalizeHistoryItem);
      try {
        localStorage.setItem(historyCacheKey(), JSON.stringify({
          savedAt: Date.now(),
          items: state.history,
        }));
      } catch { /* quota */ }
    } catch (error) {
      if (!isCurrentScope(scope)) return;
      console.warn('Server history unavailable:', error);
      try {
        const cached = JSON.parse(localStorage.getItem(historyCacheKey()) || 'null');
        state.history = cached && Array.isArray(cached.items) ? cached.items : [];
        if (!silent) toast(t('offlineHistory'));
      } catch {
        state.history = [];
      }
    }
    renderHistory();
    renderInsights();
  }

  function filteredHistory() {
    const search = ($('#historySearch').value || '').trim().toLowerCase();
    const category = $('#historyFilter').value;
    return state.history.filter((item) => {
      if (category) {
        const match = item.results.some((r) => categoryMeta(r.category).key === categoryMeta(category).key);
        if (!match) return false;
      }
      if (search) {
        const haystack = [
          item.originalFilename, item.textQuery,
          ...item.results.map((r) => `${r.item} ${r.item_zh || ''} ${r.category} ${r.reason}`),
        ].join(' ').toLowerCase();
        if (!haystack.includes(search)) return false;
      }
      return true;
    });
  }

  function renderHistory() {
    const grid = $('#historyGrid');
    const empty = $('#historyEmpty');
    if (!grid) return;

    const items = filteredHistory();
    empty.hidden = items.length > 0 || state.history.length === 0 ? true : false;
    if (state.history.length === 0) {
      grid.innerHTML = '';
      empty.hidden = false;
      return;
    }
    if (items.length === 0) {
      grid.innerHTML = '';
      empty.hidden = true;
      grid.innerHTML = `<div class="empty-state" style="grid-column:1/-1"><div class="empty-icon"><svg><use href="#i-search"/></svg></div><h3>${escapeHtml(t('noResults'))}</h3></div>`;
      return;
    }

    grid.innerHTML = items.map((item, index) => {
      const first = item.results[0];
      const name = first ? itemName(first) : item.originalFilename;
      const meta = categoryMeta(first ? first.category : item.category);
      const tags = [...new Set(item.results.map((r) => categoryMeta(r.category).key))]
        .slice(0, 3)
        .map((key) => {
          const m = categoryMeta(key);
          return `<span class="mini-pill" style="--cat:${m.css};--cat-soft:${m.soft}">${escapeHtml(m[state.lang] || m.en)}</span>`;
        }).join('');

      return `
        <button class="history-card" data-history-index="${index}">
          <div class="history-thumb">
            <img loading="lazy" src="${escapeHtml(assetUrl(item.fileUrl))}" alt="${escapeHtml(name)}" onerror="this.style.display='none'">
          </div>
          <div class="history-meta">
            <div class="history-topline">
              <span class="history-item-name">${escapeHtml(name)}</span>
              <span class="history-date">${escapeHtml(formatDate(item.uploadedAt))}</span>
            </div>
            ${item.textQuery ? `<span class="history-query">“${escapeHtml(item.textQuery)}”</span>` : `<span class="history-query">${escapeHtml(item.originalFilename || '')}</span>`}
            <div class="history-tags">${tags}</div>
          </div>
        </button>`;
    }).join('');

    $$('[data-history-index]', grid).forEach((card) => {
      card.addEventListener('click', () => {
        const item = items[Number(card.dataset.historyIndex)];
        if (item) openDetail(item);
      });
    });
  }

  function openDetail(item) {
    $('#detailTitle').textContent = item.results[0] ? itemName(item.results[0]) : item.originalFilename;
    $('#detailDate').textContent = `${t('scannedOn')} ${formatDate(item.uploadedAt)}`;

    const resultsHtml = item.results.length
      ? item.results.map((r) => {
          const meta = categoryMeta(r.category);
          const confidence = Math.round(Math.max(0, Math.min(1, Number(r.confidence) || 0)) * 100);
          return `
            <article class="result-card" style="--cat:${meta.css};--cat-soft:${meta.soft};margin-bottom:12px">
              <div class="result-top">
                <h3 class="result-name">${escapeHtml(itemName(r))}</h3>
                <span class="pill"><span class="dot"></span>${escapeHtml(categoryLabel(r.category))}</span>
              </div>
              <div class="bin-row">
                <span class="bin-chip"><span class="bin-swatch"></span>${escapeHtml(r.bin || categoryLabel(r.category))}</span>
                <div class="confidence">
                  <div class="confidence-head"><span>${escapeHtml(t('confidence'))}</span><span>${confidence}%</span></div>
                  <div class="meter"><span style="width:${confidence}%"></span></div>
                </div>
              </div>
              <div class="result-body">
                <p class="result-note"><strong>${escapeHtml(t('whyLabel'))}:</strong> ${escapeHtml(itemReason(r) || '—')}</p>
                ${itemInstructions(r) ? `<div class="instructions">${escapeHtml(itemInstructions(r))}</div>` : ''}
              </div>
            </article>`;
        }).join('')
      : `<div class="empty-state"><p>${escapeHtml(t('noResults'))}</p></div>`;

    $('#detailBody').innerHTML = `
      <img class="modal-img" src="${escapeHtml(assetUrl(item.fileUrl))}" alt="${escapeHtml(item.originalFilename)}">
      ${item.textQuery ? `<p class="result-note" style="margin-bottom:14px"><strong>${escapeHtml(t('questionAsked'))}:</strong> ${escapeHtml(item.textQuery)}</p>` : ''}
      ${resultsHtml}
      <button class="btn btn-danger btn-block" id="deleteScanBtn" style="margin-top:16px">
        <svg><use href="#i-trash"/></svg><span>${escapeHtml(t('deleteScan'))}</span>
      </button>`;

    $('#detailModal').classList.add('open');
    $('#detailModal').setAttribute('aria-hidden', 'false');
    document.body.classList.add('no-scroll');

    const scope = requestScope();
    $('#deleteScanBtn').addEventListener('click', () => {
      if (isCurrentScope(scope)) deleteScan(item);
    });
  }

  function closeDetail() {
    $('#detailModal').classList.remove('open');
    $('#detailModal').setAttribute('aria-hidden', 'true');
    document.body.classList.remove('no-scroll');
  }

  async function deleteScan(item) {
    const scope = requestScope();
    const ok = await confirmDialog(t('confirmDelete'));
    if (!ok || !isCurrentScope(scope)) return;
    try {
      await api(`/api/history/${encodeURIComponent(item.fileId)}`, { method: 'DELETE' });
      if (!isCurrentScope(scope)) return;
      state.history = state.history.filter((h) => h.fileId !== item.fileId);
      try { localStorage.removeItem(historyCacheKey(scope)); } catch { /* ignore */ }
      renderHistory();
      renderInsights();
      closeDetail();
      toast(t('deleted'));
    } catch (error) {
      if (!isCurrentScope(scope)) return;
      console.error('Delete failed:', error);
      toast(t('errorServer'));
    }
  }

  async function clearAllHistory() {
    if (!state.history.length) return;
    const scope = requestScope();
    const ok = await confirmDialog(t('confirmClear'));
    if (!ok || !isCurrentScope(scope)) return;
    try {
      await api('/api/history', { method: 'DELETE' });
      if (!isCurrentScope(scope)) return;
      state.history = [];
      try { localStorage.removeItem(historyCacheKey()); } catch { /* ignore */ }
      renderHistory();
      renderInsights();
      toast(t('cleared'));
    } catch (error) {
      if (!isCurrentScope(scope)) return;
      console.error('Clear failed:', error);
      toast(t('errorServer'));
    }
  }

  /* ---------------- confirm dialog ---------------- */

  function confirmDialog(message) {
    return new Promise((resolve) => {
      const overlay = document.createElement('div');
      overlay.className = 'modal open';
      overlay.innerHTML = `
        <div class="modal-card" style="width:min(420px,100%)" role="dialog" aria-modal="true">
          <div class="modal-body">
            <p class="result-note" style="margin-bottom:18px">${escapeHtml(message)}</p>
            <div style="display:flex;gap:8px;justify-content:flex-end">
              <button class="btn btn-ghost" data-confirm="no">${escapeHtml(t('cancel'))}</button>
              <button class="btn btn-danger" data-confirm="yes">${escapeHtml(t('delete'))}</button>
            </div>
          </div>
        </div>`;
      document.body.appendChild(overlay);
      const finish = (value) => {
        overlay.remove();
        resolve(value);
      };
      overlay.addEventListener('click', (event) => {
        const btn = event.target.closest('[data-confirm]');
        if (btn) finish(btn.dataset.confirm === 'yes');
        else if (event.target === overlay) finish(false);
      });
    });
  }

  /* ---------------- insights ---------------- */

  function renderInsights() {
    const history = state.history || [];
    const allItems = history.flatMap((h) => h.results || []);
    const total = history.length;
    const itemCount = allItems.length;

    const categoryCounts = {};
    allItems.forEach((r) => {
      const key = categoryMeta(r.category).key;
      categoryCounts[key] = (categoryCounts[key] || 0) + 1;
    });

    const recyclable = categoryCounts.recyclable || 0;
    const recyclablePct = itemCount ? Math.round((recyclable / itemCount) * 100) : 0;
    const avgConfidence = itemCount
      ? Math.round(allItems.reduce((sum, r) => sum + (Number(r.confidence) || 0), 0) / itemCount * 100)
      : 0;

    const weekAgo = Date.now() - 7 * 24 * 60 * 60 * 1000;
    const weekCount = history.filter((h) => new Date(h.uploadedAt).getTime() >= weekAgo).length;

    $('#insTotal').textContent = String(total);
    $('#insTotalSub').textContent = `${itemCount} ${t('items')}`;
    $('#insRecyclable').textContent = `${recyclablePct}%`;
    $('#insRecyclableSub').textContent = `${recyclable} / ${itemCount || 0}`;
    $('#insConfidence').textContent = `${avgConfidence}%`;
    $('#insWeek').textContent = String(weekCount);

    // Donut
    const donut = $('#donut');
    const order = ['recyclable', 'non-recyclable', 'garden', 'special', 'unknown'];
    let cursor = 0;
    const segments = [];
    const legend = [];
    order.forEach((key) => {
      const count = categoryCounts[key] || 0;
      if (!count) return;
      const share = itemCount ? (count / itemCount) * 100 : 0;
      const meta = categoryMeta(key);
      segments.push(`${meta.css} ${cursor.toFixed(2)}% ${(cursor + share).toFixed(2)}%`);
      cursor += share;
      legend.push(`
        <div class="legend-row" style="--cat:${meta.css}">
          <span class="legend-swatch"></span>
          <span class="name">${escapeHtml(meta[state.lang] || meta.en)}</span>
          <span class="val">${count}</span>
        </div>`);
    });
    donut.style.background = segments.length
      ? `conic-gradient(${segments.join(',')})`
      : 'conic-gradient(var(--surface-3) 0 100%)';
    $('#donutTotal').textContent = String(itemCount);
    $('#donutLegend').innerHTML = legend.join('') || `<div class="legend-row"><span class="name" style="color:var(--muted)">${escapeHtml(t('noDataYet'))}</span></div>`;

    // Top items
    const itemCounts = {};
    allItems.forEach((r) => {
      const name = itemName(r);
      itemCounts[name] = (itemCounts[name] || 0) + 1;
    });
    const top = Object.entries(itemCounts).sort((a, b) => b[1] - a[1]).slice(0, 6);
    const max = top.length ? top[0][1] : 1;
    $('#topItemsBars').innerHTML = top.map(([name, count]) => `
      <div class="bar-row">
        <span class="bar-label">${escapeHtml(name)}</span>
        <span class="bar-track"><span class="bar-fill" style="width:${Math.round((count / max) * 100)}%"></span></span>
        <span class="bar-val">${count}</span>
      </div>`).join('');
    $('#topItemsEmpty').hidden = top.length > 0;

    // Week chart
    const days = [];
    for (let i = 6; i >= 0; i -= 1) {
      const day = new Date();
      day.setHours(0, 0, 0, 0);
      day.setDate(day.getDate() - i);
      const next = new Date(day);
      next.setDate(next.getDate() + 1);
      const count = history.filter((h) => {
        const ts = new Date(h.uploadedAt).getTime();
        return ts >= day.getTime() && ts < next.getTime();
      }).length;
      days.push({ label: day.toLocaleDateString(langLocale(), { weekday: 'short' }), count });
    }
    const weekMax = Math.max(1, ...days.map((d) => d.count));
    $('#weekChart').innerHTML = days.map((d) => `
      <div class="week-col">
        <div class="week-bar" style="height:${Math.max(4, Math.round((d.count / weekMax) * 100))}%" title="${d.count}"></div>
        <span class="week-label">${escapeHtml(d.label)}</span>
      </div>`).join('');
  }

  /* ---------------- voice ---------------- */

  function initVoice() {
    const Recognition = window.SpeechRecognition || window.webkitSpeechRecognition;
    if (!Recognition) {
      $('#micBtn').hidden = true;
      return;
    }
    const recognition = new Recognition();
    recognition.interimResults = false;
    recognition.maxAlternatives = 1;
    recognition.lang = SPEECH_LANG[state.lang] || 'en-US';

    recognition.onresult = (event) => {
      const text = event.results[0][0].transcript;
      const input = $('#question');
      input.value = (input.value ? input.value + ' ' : '') + text;
    };
    recognition.onend = () => {
      state.recognizing = false;
      $('#micBtn').classList.remove('recording');
    };
    recognition.onerror = () => {
      state.recognizing = false;
      $('#micBtn').classList.remove('recording');
    };
    state.recognition = recognition;
  }

  function toggleVoice() {
    if (!state.recognition) return;
    if (state.recognizing) {
      state.recognition.stop();
      state.recognizing = false;
      $('#micBtn').classList.remove('recording');
      return;
    }
    state.recognition.lang = SPEECH_LANG[state.lang] || 'en-US';
    try {
      state.recognition.start();
      state.recognizing = true;
      $('#micBtn').classList.add('recording');
    } catch { /* already started */ }
  }

  /* ---------------- events ---------------- */

  function bindEvents() {
    // navigation
    $$('[data-nav]').forEach((el) => {
      el.addEventListener('click', (event) => {
        event.preventDefault();
        navigate(el.dataset.nav);
      });
    });

    // language
    $$('.lang-btn').forEach((btn) => {
      btn.addEventListener('click', () => setLanguage(btn.dataset.lang));
    });

    // theme
    $('#themeToggle').addEventListener('click', () => {
      const dark = document.documentElement.dataset.theme === 'dark';
      setTheme(dark ? 'light' : 'dark');
    });
    $('#darkToggle').addEventListener('change', (event) => {
      setTheme(event.target.checked ? 'dark' : 'light');
    });

    // settings
    $('#settingsBtn').addEventListener('click', openSettings);
    $('#mobileSettingsBtn').addEventListener('click', openSettings);
    $('#closeSettings').addEventListener('click', closeSettings);
    $('#sheetBackdrop').addEventListener('click', closeSettings);
    $('#apiBaseInput').addEventListener('change', saveApiBase);
    $('#testServerBtn').addEventListener('click', testServer);
    $('#consentToggle').addEventListener('change', (event) => {
      state.consent = event.target.checked;
      saveSettings();
      toast(t('configSaved'));
    });
    $('#clearLocalBtn').addEventListener('click', () => {
      try {
        localStorage.removeItem(historyCacheKey());
        localStorage.removeItem(STORAGE.settings);
      } catch { /* ignore */ }
      toast(t('historyCleared'));
    });

    // upload
    $('#cameraBtn').addEventListener('click', (event) => { event.stopPropagation(); $('#cameraInput').click(); });
    $('#albumBtn').addEventListener('click', (event) => { event.stopPropagation(); $('#fileInput').click(); });
    $('#dropzone').addEventListener('click', () => $('#fileInput').click());
    $('#dropzone').addEventListener('keydown', (event) => {
      if (event.key === 'Enter' || event.key === ' ') { event.preventDefault(); $('#fileInput').click(); }
    });
    $('#cameraInput').addEventListener('change', (event) => handleFile(event.target.files[0]));
    $('#fileInput').addEventListener('change', (event) => handleFile(event.target.files[0]));
    $('#removeImage').addEventListener('click', resetImage);

    const dropzone = $('#dropzone');
    ['dragenter', 'dragover'].forEach((type) => dropzone.addEventListener(type, (event) => {
      event.preventDefault();
      dropzone.classList.add('dragover');
    }));
    ['dragleave', 'drop'].forEach((type) => dropzone.addEventListener(type, (event) => {
      event.preventDefault();
      dropzone.classList.remove('dragover');
    }));
    dropzone.addEventListener('drop', (event) => {
      const file = event.dataTransfer && event.dataTransfer.files[0];
      if (file) handleFile(file);
    });

    // analyze
    $('#analyzeBtn').addEventListener('click', () => analyze());
    $('#newScanBtn').addEventListener('click', () => {
      resetImage();
      $('#question').value = '';
      $('#followupInput').value = '';
      navigate('home');
      window.scrollTo({ top: 0, behavior: 'smooth' });
    });
    $('#followupBtn').addEventListener('click', () => {
      const question = $('#followupInput').value.trim();
      if (!question) { $('#followupInput').focus(); return; }
      $('#question').value = question;
      analyze(question);
    });
    $('#followupInput').addEventListener('keydown', (event) => {
      if (event.key === 'Enter') { event.preventDefault(); $('#followupBtn').click(); }
    });
    $('#micBtn').addEventListener('click', toggleVoice);

    // history
    $('#historySearch').addEventListener('input', renderHistory);
    $('#historyFilter').addEventListener('change', renderHistory);
    $('#refreshHistory').addEventListener('click', () => loadHistory());
    $('#clearHistory').addEventListener('click', clearAllHistory);

    // detail modal
    $('#closeDetail').addEventListener('click', closeDetail);
    $('#detailModal').addEventListener('click', (event) => {
      if (event.target === $('#detailModal')) closeDetail();
    });

    // keyboard
    document.addEventListener('keydown', (event) => {
      if (event.key === 'Escape') {
        closeDetail();
        closeSettings();
      }
    });

    // system theme changes
    window.matchMedia('(prefers-color-scheme: dark)').addEventListener('change', () => {
      if (state.theme === 'system') applyTheme();
    });

    bindResultActions();
  }

  /* ---------------- init ---------------- */

  function init() {
    loadSettings();
    applyTheme();
    applyLanguage();
    bindEvents();
    initVoice();

    const hash = window.location.hash.replace('#', '');
    navigate(['history', 'insights'].includes(hash) ? hash : 'home');
    loadHistory(true);

    $('#appVersion').textContent = VERSION;
    track('pageview');
  }

  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', init);
  } else {
    init();
  }
})();
