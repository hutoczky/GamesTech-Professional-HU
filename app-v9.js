(() => {
  const RELEASE_TAG = 'gamestech-hu-v1.0.0';
  const REPO_URL = 'https://github.com/hutoczky/GamesTech-Professional-HU';
  const RELEASE_BASE = REPO_URL + '/releases/download/' + RELEASE_TAG + '/';
  const HUB_FILE = 'GamesTech_HU_PROFESSIONAL_UNIFIED_HUB_V2.0.34_R14.4_WINDOWS_DELAYED_AUTODETECT_HARD_FIX_WINDOWS_LINUX.zip';
  const MODPACK_FILE = 'GamesTech_HU_Modpack_Installer_v1.4.0_STABILITY_FIX_Windows_Linux.zip';
  const RELEASE_PAGE = REPO_URL + '/releases/tag/' + RELEASE_TAG;
  const MEMBER_KEY = 'gamestech_member_v2';
  const SESSION_KEY = 'gamestech_session_v1';

  // The published latest.json is the single release pointer.
  // The exact signed R16.10.3 asset is selected only after public byte-identical verification. Keep the known-good URL if GitHub API is temporarily rate-limited.
  const stableHubUrl = "https://github.com/hutoczky/GamesTech-Professional-HU/releases/download/gamestech-hu-r16.10.3/GamesTech_HU_Professional_HUB_R16.10.3_WINDOWS_LINUX.zip";
  let activeHubUrl = stableHubUrl;
  let activeHubTitle = 'Professional Unified HUB R16.10.3';
  let activeHubDescription = "R16.10.3 • Natív Windows + Linux • 15 játékprofil • grafikus, hitelesített frissítés és visszaállítás • Dune 1.6.05.1 / 1.6.05.0. Külön futtatókörnyezet nem kell; Elite Dangerous a meglévő beépített runtime kivétele. A fordítások részlegesek.";
  let activeDunePreview = true;
  let activeSub2Preview = true;
  let activeSub2IoStore = true;
  let activeBeamNGPreview = false;
  let activeBeamNG1692 = true;
  // The website download and latest.json both point to the verified R16.10.2 release.
  const webDownload16102 = {"version":"2.0.34-r16.10-2-native-win32-dune-16051","file":"GamesTech_HU_Professional_HUB_R16.10.2_DUNE_1.6.05.1_WINDOWS_LINUX.zip","url":"https://github.com/hutoczky/GamesTech-Professional-HU/releases/download/gamestech-hu-r16.10.2-dune-16051/GamesTech_HU_Professional_HUB_R16.10.2_DUNE_1.6.05.1_WINDOWS_LINUX.zip","sha256":"4e36dcfd1c28a3c14cc303171722768bb6e1f05ec40c3a63fb5772e656d21875","size":202742573,"published":true,"preview":false,"notes":"R16.10.2 • Windows + Linux • 15 játékprofil • Dune 1.6.05.1 / 1.6.05.0 kompatibilitás. Natív Win32/Go Windows UI és Linux indítás, telepítési/visszaállítási próbák sikeresek. A fordítás részleges; játékbeli próba nem történt."};

  const webDownload16103 = {"version":"2.0.34-r16.10-3-native-rust","file":"GamesTech_HU_Professional_HUB_R16.10.3_WINDOWS_LINUX.zip","url":"https://github.com/hutoczky/GamesTech-Professional-HU/releases/download/gamestech-hu-r16.10.3/GamesTech_HU_Professional_HUB_R16.10.3_WINDOWS_LINUX.zip","sha256":"dc9b59134cfcc591bbcb0e473ea2cc12ccbdb00b70af4a53ee6308a9f0e3c34f","size":202009713,"published":true,"preview":false,"notes":"R16.10.3 • Natív Windows + Linux • 15 játékprofil • grafikus, hitelesített frissítés és visszaállítás • Dune 1.6.05.1 / 1.6.05.0. Külön futtatókörnyezet nem kell; Elite Dangerous a meglévő beépített runtime kivétele. A fordítások részlegesek."};

  async function updateHubLinkWhenPublished(preferred = null) {
    try {
      const metadataResponse = preferred ? null : await fetch('./latest.json', { cache: 'no-store' });
      if (!preferred && !metadataResponse.ok) return false;
      const latest = preferred || await metadataResponse.json();
      if (latest.published !== true ||
          !latest.file || !latest.url || !Number.isSafeInteger(latest.size) ||
          !/^[a-f0-9]{64}$/i.test(latest.sha256 || '')) return;

      const download = new URL(latest.url);
      if (download.origin !== 'https://github.com') return;
      const match = download.pathname.match(/^\/hutoczky\/GamesTech-Professional-HU\/releases\/download\/([^/]+)\/([^/]+)$/);
      if (!match || decodeURIComponent(match[2]) !== latest.file) return;

      const api = 'https://api.github.com/repos/hutoczky/GamesTech-Professional-HU/releases/tags/' +
        encodeURIComponent(decodeURIComponent(match[1]));
      const response = await fetch(api, { cache: 'no-store', headers: { Accept: 'application/vnd.github+json' } });
      if (!response.ok) return;
      const release = await response.json();
      if (release.draft || (release.prerelease && latest.preview !== true)) return;
      const asset = Array.isArray(release.assets) && release.assets.find(entry =>
        entry.name === latest.file && entry.size === latest.size &&
        entry.state === 'uploaded' && entry.browser_download_url === latest.url &&
        (!entry.digest || entry.digest === 'sha256:' + latest.sha256.toLowerCase())
      );
      if (!asset) return;

      const previous = activeHubUrl;
      activeBeamNG1692 = [webDownload16102.url,webDownload16103.url].includes(latest.url) && !release.prerelease;
      activeHubUrl = latest.url;
      activeDunePreview = activeBeamNG1692 || ['2.0.34-r16.1-preview','2.0.34-r16.2-preview','2.0.34-r16.3-preview','2.0.34-r16.6-preview'].includes(latest.version) && latest.preview === true;
      activeBeamNGPreview = latest.version === '2.0.34-r16.6-preview' && latest.preview === true;
      activeSub2IoStore = activeBeamNG1692 || ['2.0.34-r16.3-preview','2.0.34-r16.6-preview'].includes(latest.version) && latest.preview === true;
      activeSub2Preview = (latest.version === '2.0.34-r16.2-preview' && latest.preview === true) || activeSub2IoStore;
      activeHubTitle = latest.url === webDownload16103.url ? 'Professional Unified HUB R16.10.3' : activeBeamNG1692 ? 'Professional Unified HUB R16.10.2' : activeBeamNGPreview ? 'Professional Unified HUB R16.6 – BEAMNG ELŐZETES' : activeSub2IoStore ? 'Professional Unified HUB R16.3 – IOSTORE TESZT' : activeSub2Preview ? 'Professional Unified HUB R16.2 – ELŐZETES' : activeDunePreview ? 'Professional Unified HUB R16.1 – ELŐZETES' : (latest.version || '').includes('all-backends')
        ? 'Professional Unified HUB R14.4 – All Backends Fix'
        : 'Professional Unified HUB ' + (latest.version || '– aktuális kiadás');
      activeHubDescription = String(latest.notes || 'Windows + Linux • grafikus GamesTech fordító').slice(0, 240);
      document.querySelectorAll('button.protected-link[data-protected-url]').forEach(button => {
        if (decodeURIComponent(button.dataset.protectedUrl) === previous) {
          button.dataset.protectedUrl = encodeURIComponent(activeHubUrl);
        }
      });
      const visibleTitle = document.querySelector('[data-hub-download-title]');
      const visibleDescription = document.querySelector('[data-hub-download-description]');
      if (visibleTitle) visibleTitle.textContent = activeHubTitle;
      if (visibleDescription) visibleDescription.textContent = activeHubDescription;
      if (pendingProtectedUrl === previous) pendingProtectedUrl = activeHubUrl;
      return true;
    } catch {
      // No verifiable released asset: keep the stable public ZIP.
    }
  }
  void updateHubLinkWhenPublished(webDownload16103).then(ready => {
    if (!ready) return updateHubLinkWhenPublished();
  });

  const modal = document.getElementById('modal');
  const title = document.getElementById('modal-title');
  const body = document.getElementById('modal-body');
  const actions = document.getElementById('modal-actions');
  const toast = document.querySelector('.toast');
  let toastTimer;
  let pendingProtectedUrl = '';
  const centralEndpoint = (() => { try { const u=new URL(window.GT_HU_CENTRAL_AUTH_ENDPOINT); return u.protocol==='https:' && u.pathname==='/' && !u.username && !u.password && !u.search && !u.hash ? u.origin : null; } catch { return null; } })();
  let centralToken=null, centralMember=null, centralEpoch=0;
  let pendingRecoveryKey = null; // Only a digest and account snapshot; never a plaintext key.
  const recoveryFailure = 'A jelszó nem állítható vissza a megadott adatokkal. Kizárólag az ebben a böngészőben korábban mentett és aktivált, még fel nem használt kulcs érvényes. Kulcs nélkül a jelszó nem állítható vissza.';


  const escapeHtml = (value = '') =>
    String(value).replace(/[&<>"']/g, ch => ({
      '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#039;'
    })[ch]);

  const getStoredAccount = () => {
    try {
      const raw = localStorage.getItem(MEMBER_KEY);
      if (!raw) return null;
      const account = JSON.parse(raw);
      if (!account?.name || !account?.email || !account?.passwordHash) return null;
      return account;
    } catch {
      return null;
    }
  };

  const getMember = () => {
    const account = getStoredAccount();
    if (!account) return null;
    const sessionEmail = sessionStorage.getItem(SESSION_KEY);
    const expected = account.sessionRevision
      ? JSON.stringify([account.email, account.sessionRevision])
      : account.email;
    return sessionEmail === expected ? account : null;
  };

  const accessMember = () => centralMember || getMember();
  const centralEntry = () => centralEndpoint ? '<button type="button" class="secondary-action" data-auth-choice="central">Központi fiók – új fiók / belépés</button><button type="button" class="secondary-action" data-auth-choice="central-reset">Központi fiók: elfelejtett jelszó (új gépen is)</button><p class="auth-copy">A központi fiók új gépen is elérhető. A korábbi helyi profil külön marad, és csak ugyanabban a böngészőben állítható vissza.</p>' : '';
  const storeSession = (account) => sessionStorage.setItem(SESSION_KEY, account.sessionRevision
    ? JSON.stringify([account.email, account.sessionRevision])
    : account.email);

  const updateAccountUI = () => {
    const joinButton = document.querySelector('.top-join');
    if (!joinButton) return;

    const member = accessMember();
    const label = joinButton.querySelector('span');

    if (member) {
      joinButton.classList.add('account-active');
      joinButton.dataset.account = 'Bejelentkezve';
      joinButton.setAttribute('aria-label', 'Bejelentkezve: ' + member.name + ' – fiók megnyitása');
      if (label) {
        label.innerHTML =
          '<span class="login-state-line">✓ Bejelentkezve</span>' +
          '<span class="login-user-line">' + escapeHtml(member.name) + '</span>';
      }
    } else {
      joinButton.classList.remove('account-active');
      delete joinButton.dataset.account;
      joinButton.setAttribute('aria-label', 'Regisztráció / belépés');
      if (label) label.textContent = 'Csatlakozz most';
    }
  };

  const hashPassword = async (value) => {
    const bytes = new TextEncoder().encode(value);
    const digest = await crypto.subtle.digest('SHA-256', bytes);
    return Array.from(new Uint8Array(digest))
      .map(b => b.toString(16).padStart(2, '0'))
      .join('');
  };

  // A local recovery key contains 128 random bits, shown only on the current
  // authenticated browser. No mail is sent and no identity server is involved.
  const randomHex = () => Array.from(crypto.getRandomValues(new Uint8Array(16)),
    b => b.toString(16).padStart(2, '0')).join('');

  const recoveryDigest = (key) => hashPassword('gamestech-local-recovery-v1:' + key);
  const normalizeRecoveryKey = (value) => {
    const raw = String(value || '').trim().toLowerCase();
    if (!/^(?:[a-f0-9]{32}|[a-f0-9]{8}(?:-[a-f0-9]{8}){3})$/.test(raw)) return '';
    return raw.replace(/-/g, '');
  };
  const displayRecoveryKey = (key) => key.match(/.{8}/g).join('-').toUpperCase();
  const sameAccount = (snapshot) => localStorage.getItem(MEMBER_KEY) === snapshot;
  // Serialize recovery writes across same-origin tabs where Web Locks are
  // supported. The synchronous compare-and-set also avoids stale async work.
  const withMemberWrite = (action) => navigator.locks?.request
    ? navigator.locks.request('gamestech-local-member-recovery-v1', action)
    : Promise.resolve(action());
  const validNewPassword = (value) => value.length >= 6 && value.length <= 128;

  const isValidEmail = (value) => {
    const email = String(value ?? '').trim();
    if (!email) return false;
    const input = document.createElement('input');
    input.type = 'email';
    input.required = true;
    input.value = email;
    return input.checkValidity();
  };

  const showToast = (message) => {
    toast.textContent = message;
    toast.classList.add('show');
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => toast.classList.remove('show'), 2200);
  };

  const openModal = (heading, html, actionHtml = '', mode = '') => {
    pendingRecoveryKey = null;
    title.textContent = heading;
    body.innerHTML = html;
    actions.innerHTML = actionHtml;
    modal.classList.remove('auth-mode', 'account-mode');
    if (mode) modal.classList.add(mode);
    modal.classList.add('open');
    modal.setAttribute('aria-hidden', 'false');
    document.body.style.overflow = 'hidden';
    requestAnimationFrame(() => modal.querySelector('input, button, a')?.focus());
  };

  const closeModal = () => {
    pendingRecoveryKey = null;
    // Do not retain a revealed key or entered recovery credentials in a hidden modal.
    body.querySelector('#recovery-activate-form, #recovery-key-form, #recovery-reset-form, #central-auth-frame')?.remove();
    modal.classList.remove('open');
    modal.setAttribute('aria-hidden', 'true');
    document.body.style.overflow = '';
  };

  const protectedButton = (label, url, primary = false) =>
    '<button type="button" class="' + (primary ? 'primary ' : '') +
    'protected-link" data-protected-url="' + encodeURIComponent(url) + '">' +
    escapeHtml(label) + '</button>';

  const downloadActions = () =>
    protectedButton('Fordító HUB letöltése', activeHubUrl, true) +
    protectedButton('Modpack Installer letöltése', RELEASE_BASE + MODPACK_FILE);

  const rulesButton = (label = 'Titoktartás és terjesztési szabályok') =>
    '<button type="button" class="rules-link" data-open-rules>' + escapeHtml(label) + '</button>';

  const rulesBody = () =>
    '<div class="policy-intro"><b>GamesTech Professional HU – titoktartási és terjesztési szabályok</b>' +
      '<small>Hatályos: 2026. október 4.</small></div>' +
    '<div class="policy-section"><h3>1. Engedélyezett használat</h3>' +
      '<p>A nyilvánosan kiadott GamesTech fordító HUB és fordítási csomagok letölthetők és használhatók saját célra, jogszerűen beszerzett játékpéldánnyal.</p>' +
      '<p>Másokkal az <b>eredeti GamesTech weboldal vagy hivatalos letöltési oldal linkje</b> szabadon megosztható.</p></div>' +
    '<div class="policy-section"><h3>2. Terjesztési korlátozások</h3>' +
      '<p>Írásos engedély nélkül tilos a GamesTech csomagokat más webhelyre, fájlmegosztóra vagy saját letöltési tárhelyre újrafeltölteni, tükrözni, újracsomagolni vagy módosított formában továbbterjeszteni.</p>' +
      '<p>Tilos a fordítás vagy a telepítő értékesítése, fizetős csomag részeként történő terjesztése, illetve a GamesTech név, logó, szerzői jelölések vagy frissítési információk eltávolítása vagy megtévesztő módosítása.</p></div>' +
    '<div class="policy-section"><h3>3. Titoktartás – nem nyilvános anyagok</h3>' +
      '<p>A még nem publikált tesztverziók, előzetes build-ek, privát letöltési linkek, hozzáférési adatok, kulcsok, belső dokumentumok és külön megjelölt tesztanyagok bizalmasak. Ezeket a címzett nem teheti közzé és nem adhatja tovább engedély nélkül.</p>' +
      '<p>A már nyilvánosan közzétett GamesTech kiadás önmagában nem minősül bizalmas anyagnak; arra a fenti terjesztési szabályok vonatkoznak.</p></div>' +
    '<div class="policy-section"><h3>4. Módosítás és saját kiadás</h3>' +
      '<p>Saját módosított változat GamesTech kiadásként nem terjeszthető. Javítási vagy együttműködési javaslat küldhető a projektnek, de a hivatalos kiadás megjelölését csak a GamesTech projekt használhatja.</p></div>' +
    '<div class="policy-section"><h3>5. Harmadik felek jogai</h3>' +
      '<p>A játékok, játéknevek, képek és egyéb harmadik féltől származó elemek jogai az eredeti jogosultakat illetik. A GamesTech fordítás nem ad tulajdonjogot az alapjátékhoz vagy annak védett tartalmaihoz.</p></div>' +
    '<div class="policy-section"><h3>6. Elfogadás</h3>' +
      '<p>A GamesTech csomag letöltésével vagy használatával a felhasználó tudomásul veszi ezeket a szabályokat. Külön tesztprogram vagy privát hozzáférés esetén további feltételek is érvényesek lehetnek.</p></div>';

  const openRules = () => openModal(
    'Titoktartás és terjesztési szabályok',
    rulesBody(),
    '<button type="button" class="primary" data-close>Rendben</button>'
  );

  const downloadsBody = () => {
    const member = accessMember();
    const status = member
      ? '<div class="member-status ok">✓ Regisztrált hozzáférés aktív: <b>' + escapeHtml(member.name) + '</b></div>'
      : '<div class="member-status locked">🔒 A letöltéshez regisztráció szükséges.</div>';

    return status +
      '<p>A legújabb GamesTech fordító és telepítő csomagok innen közvetlenül letölthetők.</p>' +
      '<div class="download-grid">' +
        '<div class="download-item"><b data-hub-download-title>' + escapeHtml(activeHubTitle) + '</b><small data-hub-download-description>' + escapeHtml(activeHubDescription) + '</small></div>' +
        '<div class="download-item"><b>BeamNG.drive – ' + (activeBeamNG1692 ? 'R99' : 'R16.6') + '</b><small>' + (activeBeamNG1692 ? 'Steam build 27318751 • 30 343 magyarított rekord • Nem teljes fordítás' : activeBeamNGPreview ? '15 játékprofil • 6 399/30 810 magyar rekord (20,77%) • +2 703 új' : 'Az R16.6 csomag elkészült; a nyilvános ZIP ellenőrzése még szükséges.') + '</small></div>' +
        '<div class="download-item"><b>Modpack Installer v1.4.0</b><small>Windows + Linux • stabilitási javítás</small></div>' +
      '</div>' +
      '<div class="rules-notice"><span>A letöltéssel elfogadod a GamesTech terjesztési szabályait.</span>' +
        rulesButton('Szabályok megtekintése') +
      '</div>';
  };

  let centralInitialPage='login';
  const openCentralAuth = (page='login') => {
    centralInitialPage=page;
    if(!centralEndpoint)return;
    openModal('Központi GamesTech fiók','<iframe id="central-auth-frame" src="auth-service/candidate.html" title="Központi fiók kezelése" style="width:100%;height:min(66vh,640px);border:0"></iframe>', '<button type="button" class="back-auth secondary-action">← Fiókválasztás</button>'+(pendingProtectedUrl?'<button type="button" class="primary continue-protected">Folytatás a letöltéshez</button>':''),'auth-mode');
  };
  const openAccountGateway = (targetUrl = '', preferLocal = false) => {
    pendingProtectedUrl = targetUrl || '';
    if(centralMember && !preferLocal){openCentralAuth();return;}
    const member = getMember();

    if (member) {
      openModal(
        'Fiók és hozzáférés',
        '<div class="account-hero">' +
          '<div class="member-avatar studio-avatar">GT</div>' +
          '<div class="account-meta">' +
            '<span class="auth-kicker">AKTÍV MUNKAMENET</span>' +
            '<b>' + escapeHtml(member.name) + '</b>' +
            '<small>' + escapeHtml(member.email) + '</small>' +
          '</div>' +
          '<span class="online-pill"><i></i> Bejelentkezve</span>' +
        '</div>' +
        '<div class="access-strip"><span>✓ Fordító HUB</span><span>✓ Letöltések</span><span>✓ Frissítések</span></div>' +
        '<p class="auth-copy">A hozzáférés aktív ezen a böngészőn. A fordító HUB és a letöltések elérhetők.</p>' +
        '<div class="local-security-note"><span class="note-dot"></span><p>' +
          (member.recoveryKeyHash ? 'Helyreállítási kulcs beállítva. Az új kulcs aktiválása érvényteleníti a régit.' : 'Állíts be egyszer használható helyreállítási kulcsot arra az esetre, ha elfelejted a jelszavad.') +
        '</p></div>' +
        '<button type="button" class="secondary-action" data-auth-choice="recovery-key">Helyreállítási kulcs ' +
          (member.recoveryKeyHash ? 'cseréje' : 'létrehozása') + '</button>' + centralEntry(),
        (pendingProtectedUrl
          ? '<button type="button" class="primary continue-protected">Folytatás</button>'
          : '') +
        '<button type="button" class="logout-member danger-ghost">Kijelentkezés</button>',
        'account-mode'
      );
      return;
    }

    if(centralEndpoint){
      openModal('Csatlakozz a GamesTech közösséghez',
        '<div class="auth-welcome"><span class="auth-kicker">GAMESTECH ACCESS</span><p>A központi fiók új gépen és böngészőben is elérhető. Mentsd el külön az azonosítót és a helyreállítási kódot.</p></div>'+
        '<div class="auth-choice-grid"><button type="button" class="auth-choice primary-choice" data-auth-choice="central-register"><span class="auth-choice-icon">＋</span><b>Regisztráció</b><small>Új központi fiók</small></button>'+
        '<button type="button" class="auth-choice" data-auth-choice="central"><span class="auth-choice-icon">↳</span><b>Belépés</b><small>Központi fiók</small></button></div>'+
        '<button type="button" class="secondary-action" data-auth-choice="central-reset">Elfelejtett jelszó (új gépen is)</button>'+
        '<div class="local-security-note"><span class="note-dot"></span><p>A korábbi helyi profil csak az eredeti böngészőben működik. Már meglévő helyi fiókkal továbbra is be lehet lépni; új központi fiókhoz külön azonosító kell.</p></div>'+
        '<button type="button" class="secondary-action" data-auth-choice="login">Korábbi helyi fiók – belépés</button><button type="button" class="secondary-action" data-auth-choice="forgot-password">Korábbi helyi fiók – helyreállítás</button>'+
        '<p><a href="https://gamestech-hu-auth.solidguppy512.chatgpt.site/privacy" target="_blank" rel="noopener noreferrer">Adatkezelési tájékoztató</a></p>','','auth-mode');return;
    }

    openModal(
      'Csatlakozz a GamesTech közösséghez',
      '<div class="auth-welcome">' +
        '<span class="auth-kicker">GAMESTECH ACCESS</span>' +
        '<p>Regisztrálj új hozzáférést, vagy lépj be a már létrehozott fiókoddal.</p>' +
      '</div>' +
      '<div class="auth-choice-grid">' +
        '<button type="button" class="auth-choice primary-choice" data-auth-choice="register">' +
          '<span class="auth-choice-icon">＋</span><b>' + (centralEndpoint?'Helyi regisztráció':'Regisztráció') + '</b><small>Új GamesTech hozzáférés létrehozása</small><span class="choice-arrow">→</span>' +
        '</button>' +
        '<button type="button" class="auth-choice" data-auth-choice="login">' +
          '<span class="auth-choice-icon">↳</span><b>' + (centralEndpoint?'Helyi belépés':'Belépés') + '</b><small>Meglévő hozzáférés használata</small><span class="choice-arrow">→</span>' +
        '</button>' +
      '</div>' +
      '<div class="local-security-note"><span class="note-dot"></span><p>Elfelejtetted a jelszavad? A fiókodnál korábban elmentett helyreállítási kulccsal új jelszót állíthatsz be ugyanebben a böngészőben.</p></div>' +
      '<button type="button" class="secondary-action" data-auth-choice="forgot-password">' + (centralEndpoint?'Helyi fiók: elfelejtett jelszó':'Elfelejtett jelszó') + '</button>' + centralEntry(),
      '',
      'auth-mode'
    );
  };

  const openRegistration = () => {
    openModal(
      'Regisztráció',
      '<div class="auth-welcome compact">' +
        '<span class="auth-kicker">ÚJ GAMESTECH FIÓK</span>' +
        '<p>Hozd létre a hozzáférésedet a GamesTech fordító HUB és a letöltések eléréséhez.</p>' +
      '</div>' +
      '<form id="registration-form" class="registration-form studio-form" novalidate>' +
        '<div class="form-field">' +
          '<label for="reg-name"><span>Megjelenített név</span><small>Ez jelenik meg belépés után.</small></label>' +
          '<div class="input-shell"><span class="input-mark">Aa</span><input id="reg-name" name="name" autocomplete="name" minlength="2" maxlength="48" required placeholder="pl. GamesTech"></div>' +
        '</div>' +
        '<div class="form-field">' +
          '<label for="reg-email"><span>E-mail cím</span><small>A belépési azonosítód.</small></label>' +
          '<div class="input-shell"><span class="input-mark">@</span><input id="reg-email" name="email" type="email" autocomplete="email" maxlength="120" required placeholder="nev@pelda.hu"></div>' +
        '</div>' +
        '<div class="form-field">' +
          '<label for="reg-password"><span>Jelszó</span><small>Minimum 6 karakter.</small></label>' +
          '<div class="input-shell"><span class="input-mark">••</span><input id="reg-password" name="password" type="password" autocomplete="new-password" minlength="6" maxlength="128" required placeholder="Legalább 6 karakter"><button class="password-toggle" type="button" data-toggle-password="reg-password" aria-label="Jelszó megjelenítése">Mutat</button></div>' +
        '</div>' +
        '<label class="consent-card consent-row"><input name="consent" type="checkbox" required><span><b>Helyi profil és felhasználási szabályok elfogadása</b><small>A fiókadatok ezen a böngészőn kerülnek tárolásra, és elfogadod a titoktartási és terjesztési szabályokat.</small></span></label>' +
        '<div class="rules-inline-wrap">' + rulesButton('Titoktartási és terjesztési szabályok megnyitása') + '</div>' +
        '<div class="local-security-note"><span class="note-dot"></span><p>A fiókadataid ezen a böngészőn tárolódnak. A jelszó nem olvasható szövegként kerül mentésre. A későbbi jelszó-helyreállításhoz belépés után hozz létre és ments el egy helyreállítási kulcsot.</p></div>' +
        '<p class="form-error" id="registration-error" role="alert"></p>' +
      '</form>',
      '<button type="button" class="back-auth secondary-action">← Vissza</button>' +
      '<button type="submit" form="registration-form" class="primary auth-submit">Regisztráció <span>→</span></button>',
      'auth-mode'
    );
  };

  const openLogin = () => {
    openModal(
      'Belépés',
      '<div class="auth-welcome compact">' +
        '<span class="auth-kicker">GAMESTECH ACCESS</span>' +
        '<p>Lépj be a korábban ezen a böngészőn létrehozott fiókoddal.</p>' +
      '</div>' +
      '<form id="login-form" class="registration-form studio-form" novalidate>' +
        '<div class="form-field">' +
          '<label for="login-email"><span>E-mail cím</span><small>A regisztrált címed.</small></label>' +
          '<div class="input-shell"><span class="input-mark">@</span><input id="login-email" name="email" type="email" autocomplete="email" required placeholder="nev@pelda.hu"></div>' +
        '</div>' +
        '<div class="form-field">' +
          '<label for="login-password"><span>Jelszó</span><small>A helyi fiókod jelszava.</small></label>' +
          '<div class="input-shell"><span class="input-mark">••</span><input id="login-password" name="password" type="password" autocomplete="current-password" required placeholder="Jelszó"><button class="password-toggle" type="button" data-toggle-password="login-password" aria-label="Jelszó megjelenítése">Mutat</button></div>' +
        '</div>' +
        '<div class="local-security-note"><span class="note-dot"></span><p>A fiókod azon a böngészőn érhető el, ahol regisztráltál. Ha elfelejtetted a jelszavad, a korábban elmentett helyreállítási kulccsal új jelszót állíthatsz be.</p></div>' +
        '<button type="button" class="secondary-action" data-auth-choice="forgot-password">' + (centralEndpoint?'Helyi fiók: elfelejtett jelszó':'Elfelejtett jelszó') + '</button>' +
        '<p class="form-error" id="login-error" role="alert"></p>' +
      '</form>',
      '<button type="button" class="back-auth secondary-action">← Vissza</button>' +
      '<button type="submit" form="login-form" class="primary auth-submit">Belépés <span>→</span></button>',
      'auth-mode'
    );
  };

  const openPasswordReset = () => {
    openModal(
      'Elfelejtett jelszó',
      '<div class="auth-welcome compact"><span class="auth-kicker">HELYI HELYREÁLLÍTÁS</span>' +
        '<p>Add meg a regisztrációkor használt e-mail címedet, a korábban elmentett egyszer használható helyreállítási kulcsot és az új jelszavadat. A jelszó helyreállítása csak ezen a böngészőn működik, ahol regisztráltál. E-mailt nem küldünk. Kulcs nélkül az elfelejtett helyi jelszó nem állítható vissza. Ha még be tudsz lépni, a Fiók és hozzáférés menüben létrehozhatsz és elmenthetsz egy kulcsot.</p></div>' +
      '<form id="recovery-reset-form" class="registration-form studio-form" novalidate>' +
        '<div class="form-field"><label for="reset-email"><span>E-mail cím</span></label>' +
        '<div class="input-shell"><span class="input-mark">@</span><input id="reset-email" name="email" type="email" autocomplete="email" required maxlength="120"></div></div>' +
        '<div class="form-field"><label for="reset-key"><span>Helyreállítási kulcs</span><small>A korábban elmentett 32 hexadecimális karakterből álló kulcs.</small></label>' +
        '<div class="input-shell"><span class="input-mark">••</span><input id="reset-key" name="key" type="password" autocomplete="off" spellcheck="false" maxlength="35" required placeholder="XXXXXXXX-XXXXXXXX-XXXXXXXX-XXXXXXXX"><button class="password-toggle" type="button" data-toggle-password="reset-key" aria-label="Kulcs megjelenítése">Mutat</button></div></div>' +
        '<div class="form-field"><label for="reset-password"><span>Új jelszó</span><small>Minimum 6 karakter.</small></label>' +
        '<div class="input-shell"><span class="input-mark">••</span><input id="reset-password" name="password" type="password" autocomplete="new-password" minlength="6" maxlength="128" required><button class="password-toggle" type="button" data-toggle-password="reset-password" aria-label="Jelszó megjelenítése">Mutat</button></div></div>' +
        '<div class="form-field"><label for="reset-confirm"><span>Új jelszó megerősítése</span></label>' +
        '<div class="input-shell"><span class="input-mark">••</span><input id="reset-confirm" name="confirm" type="password" autocomplete="new-password" minlength="6" maxlength="128" required></div></div>' +
        '<p class="form-error" id="recovery-reset-error" role="alert"></p></form>',
      '<button type="button" class="back-login secondary-action">← Belépés</button>' +
      '<button type="submit" form="recovery-reset-form" class="primary auth-submit">Új jelszó beállítása <span>→</span></button>',
      'auth-mode'
    );
  };

  const openRecoveryKeySetup = () => {
    if (!getMember()) { openLogin(); return; }
    openModal(
      'Helyreállítási kulcs',
      '<div class="auth-welcome compact"><span class="auth-kicker">HELYI HELYREÁLLÍTÁS</span>' +
        '<p>Igazold a jelenlegi jelszavadat. Ezután megjelenik egy új, egyszer használható kulcs. Csak az elmentését igazoló külön lépés után válik aktívvá, és csak ezen a böngészőn használható.</p></div>' +
      '<form id="recovery-key-form" class="registration-form studio-form" novalidate>' +
        '<div class="form-field"><label for="recovery-current-password"><span>Jelenlegi jelszó</span></label>' +
        '<div class="input-shell"><span class="input-mark">••</span><input id="recovery-current-password" name="password" type="password" autocomplete="current-password" maxlength="128" required><button class="password-toggle" type="button" data-toggle-password="recovery-current-password" aria-label="Jelszó megjelenítése">Mutat</button></div></div>' +
        '<p class="form-error" id="recovery-key-error" role="alert"></p></form>',
      '<button type="button" class="back-auth secondary-action">← Fiók</button>' +
      '<button type="submit" form="recovery-key-form" class="primary auth-submit">Kulcs előkészítése <span>→</span></button>',
      'auth-mode'
    );
  };

  const showRecoveryKey = (key, digest, snapshot) => {
    openModal(
      'Mentsd el a helyreállítási kulcsot',
      '<div class="auth-welcome compact"><span class="auth-kicker">EGYSZER HASZNÁLHATÓ KULCS</span>' +
        '<p>Tárold biztonságos helyen. Aktiválás után a kulcs szövege nem kérdezhető le. A régi kulcs csak az aktiváláskor válik érvénytelenné.</p></div>' +
      '<form id="recovery-activate-form" class="registration-form studio-form" novalidate>' +
        '<div class="form-field"><label for="new-recovery-key"><span>Új helyreállítási kulcs</span><small>Másold ki a kulcsot.</small></label>' +
        '<div class="input-shell"><input id="new-recovery-key" type="text" readonly autocomplete="off" spellcheck="false" value="' + displayRecoveryKey(key) + '"></div></div>' +
        '<label class="consent-card"><input name="saved" type="checkbox" required><span><b>Biztonságosan elmentettem a kulcsot.</b><small>Az aktiválással a korábban létrehozott kulcs érvénytelenné válik.</small></span></label>' +
        '<p class="form-error" id="recovery-activate-error" role="alert"></p></form>',
      '<button type="button" class="back-auth secondary-action">← Mégse</button>' +
      '<button type="submit" form="recovery-activate-form" class="primary auth-submit">Kulcs aktiválása <span>→</span></button>',
      'auth-mode'
    );
    pendingRecoveryKey = { digest, snapshot };
  };

  const refreshCentralSession=async()=>{
    if(!centralEndpoint||!centralToken)return false;
    const token=centralToken, epoch=centralEpoch;
    try{
      const res=await fetch(centralEndpoint+'/v1/session',{method:'POST',credentials:'omit',cache:'no-store',redirect:'error',headers:{'Content-Type':'application/json','X-GamesTech-Session':'Bearer '+token},body:'{}'});
      const data=await res.json();
      if(epoch!==centralEpoch||token!==centralToken)return false;
      if(!res.ok||!data.ok||typeof data.displayName!=='string'||!/^[a-f0-9]{32}$/.test(data.id))throw Error('session');
      centralMember={name:data.displayName,central:true};updateAccountUI();return true;
    }catch{if(epoch===centralEpoch&&token===centralToken){centralToken=null;centralMember=null;centralEpoch++;updateAccountUI();}return false;}
  };
  window.addEventListener('message',async e=>{
    const frame=document.getElementById('central-auth-frame');
    if(!centralEndpoint||!frame||e.source!==frame.contentWindow||e.origin!==location.origin)return;
    const data=e.data;
    if(data?.kind==='gt-auth-ready') {
      if(centralInitialPage==='recover')frame.contentWindow.postMessage({kind:'gt-auth-show-recover'},location.origin);
      else if(centralInitialPage==='register')frame.contentWindow.postMessage({kind:'gt-auth-show-register'},location.origin);
      else if(centralToken)frame.contentWindow.postMessage({kind:'gt-auth-resume',token:centralToken},location.origin);
    }
    if(data?.kind==='gt-auth-session'&&/^[a-f0-9]{64}$/.test(data.token||'')){centralToken=data.token;centralMember=null;centralEpoch++;await refreshCentralSession();}
    if(data?.kind==='gt-auth-logout'){centralToken=null;centralMember=null;centralEpoch++;updateAccountUI();}
  });
  const openCentralProtected=async(url)=>{
    // Open synchronously from the user gesture, separating the opener before navigation.
    const popup=window.open('about:blank','_blank'); if(popup)popup.opener=null;
    if(await refreshCentralSession()){
      pendingProtectedUrl='';closeModal();
      if(popup)popup.location.replace(url);else window.location.assign(url);
    }else{
      popup?.close();openAccountGateway(url);showToast('A központi munkamenet nem érvényes. Jelentkezz be újra.');
    }
  };
  const continueProtected = () => {
    if (!pendingProtectedUrl) return;
    if (centralToken) { void openCentralProtected(pendingProtectedUrl); return; }
    if (!getMember()) { openAccountGateway(pendingProtectedUrl); return; }
    const url = pendingProtectedUrl;
    pendingProtectedUrl = '';
    closeModal();
    window.open(url, '_blank', 'noopener,noreferrer');
  };

  const requireRegistration = (url) => {
    if(centralToken){void openCentralProtected(url);return;}
    if (!getMember()) {
      openAccountGateway(url);
      return;
    }
    window.open(url, '_blank', 'noopener,noreferrer');
  };

  document.querySelectorAll('[data-close]').forEach(el => el.addEventListener('click', closeModal));
  document.addEventListener('keydown', (e) => { if (e.key === 'Escape') closeModal(); });

  modal.addEventListener('click', (e) => {
    const closeLink = e.target.closest('[data-close]');
    if (closeLink) {
      closeModal();
      return;
    }

    const rulesLink = e.target.closest('[data-open-rules]');
    if (rulesLink) {
      openRules();
      return;
    }

    const protectedLink = e.target.closest('[data-protected-url]');
    if (protectedLink) {
      requireRegistration(decodeURIComponent(protectedLink.dataset.protectedUrl));
      return;
    }

    if (e.target.closest('.continue-protected')) {
      continueProtected();
      return;
    }

    const passwordToggle = e.target.closest('[data-toggle-password]');
    if (passwordToggle) {
      const input = document.getElementById(passwordToggle.dataset.togglePassword);
      if (input) {
        const reveal = input.type === 'password';
        input.type = reveal ? 'text' : 'password';
        passwordToggle.textContent = reveal ? 'Rejt' : 'Mutat';
        passwordToggle.setAttribute('aria-label', reveal ? 'Jelszó elrejtése' : 'Jelszó megjelenítése');
        input.focus();
      }
      return;
    }

    const authChoice = e.target.closest('[data-auth-choice]');
    if (authChoice) {
      if(authChoice.dataset.authChoice==='central')openCentralAuth();
      if(authChoice.dataset.authChoice==='central-register')openCentralAuth('register');
      if(authChoice.dataset.authChoice==='central-reset')openCentralAuth('recover');
      if (authChoice.dataset.authChoice === 'register') openRegistration();
      if (authChoice.dataset.authChoice === 'login') openLogin();
      if (authChoice.dataset.authChoice === 'forgot-password') openPasswordReset();
      if (authChoice.dataset.authChoice === 'recovery-key') openRecoveryKeySetup();
      return;
    }

    if (e.target.closest('.back-login')) {
      openLogin();
      return;
    }

    if (e.target.closest('.back-auth')) {
      openAccountGateway(pendingProtectedUrl,true);
      return;
    }

    if (e.target.closest('.logout-member')) {
      sessionStorage.removeItem(SESSION_KEY);
      updateAccountUI();
      pendingProtectedUrl = '';
      showToast('Kijelentkezés kész');
      openAccountGateway();
    }
  });

  const setFormError = (form, errorEl, message, fieldName = '') => {
    errorEl.textContent = message;
    form.querySelectorAll('.form-field').forEach(el => el.classList.remove('field-error'));
    if (fieldName) form.elements[fieldName]?.closest('.form-field')?.classList.add('field-error');
  };

  modal.addEventListener('input', (e) => {
    e.target.closest('.form-field')?.classList.remove('field-error');
    const form = e.target.closest('form');
    form?.querySelector('.form-error') && (form.querySelector('.form-error').textContent = '');
  });

  const withRecoveryForm = async (form, action) => {
    if (form.dataset.busy) return;
    form.dataset.busy = 'true';
    const submit = actions.querySelector('[type="submit"]');
    if (submit) submit.disabled = true;
    try {
      await action();
    } catch {
      if (form.isConnected && modal.classList.contains('open')) {
        const error = form.querySelector('.form-error');
        if (error) setFormError(form, error, 'A művelet nem sikerült. Próbáld újra.');
      }
    } finally {
      delete form.dataset.busy;
      if (submit) submit.disabled = false;
    }
  };

  modal.addEventListener('submit', async (e) => {
    if (e.target.id === 'recovery-key-form') {
      e.preventDefault();
      const form = e.target;
      await withRecoveryForm(form, async () => {
        const error = form.querySelector('.form-error');
        const snapshot = localStorage.getItem(MEMBER_KEY);
        const account = getMember();
        if (!account || !form.elements.password.value) {
          setFormError(form, error, 'A jelenlegi jelszó ellenőrzése sikertelen.', 'password');
          return;
        }
        const passwordHash = await hashPassword(form.elements.password.value);
        if (!form.isConnected || !modal.classList.contains('open')) return;
        if (passwordHash !== account.passwordHash || !sameAccount(snapshot) || !getMember()) {
          setFormError(form, error, 'A jelenlegi jelszó ellenőrzése sikertelen.', 'password');
          return;
        }
        const key = randomHex();
        const digest = await recoveryDigest(key);
        if (!form.isConnected || !modal.classList.contains('open') || !sameAccount(snapshot) || !getMember()) return;
        showRecoveryKey(key, digest, snapshot);
      });
      return;
    }

    if (e.target.id === 'recovery-activate-form') {
      e.preventDefault();
      const form = e.target;
      const error = form.querySelector('.form-error');
      const pending = pendingRecoveryKey;
      const account = getMember();
      if (!form.elements.saved.checked) {
        setFormError(form, error, 'Előbb mentsd el a kulcsot, majd jelöld be a megerősítést.');
        return;
      }
      if (!pending || !account || !sameAccount(pending.snapshot)) {
        setFormError(form, error, 'A fiók állapota megváltozott. Indítsd újra a kulcs létrehozását.');
        return;
      }
      await withRecoveryForm(form, async () => {
        const saved = await withMemberWrite(() => {
          if (!form.isConnected || pendingRecoveryKey !== pending ||
              !sameAccount(pending.snapshot) || !getMember()) return false;
          localStorage.setItem(MEMBER_KEY, JSON.stringify({
            ...account, recoveryKeyHash: pending.digest, recoveryCreatedAt: new Date().toISOString()
          }));
          return true;
        });
        if (!form.isConnected || !modal.classList.contains('open')) return;
        if (!saved) {
          setFormError(form, error, 'A fiók állapota megváltozott. Indítsd újra a kulcs létrehozását.');
          return;
        }
        showToast('Helyreállítási kulcs aktiválva');
        openAccountGateway(pendingProtectedUrl);
      });
      return;
    }

    if (e.target.id === 'recovery-reset-form') {
      e.preventDefault();
      const form = e.target;
      await withRecoveryForm(form, async () => {
        const error = form.querySelector('.form-error');
        const email = form.elements.email.value.trim().toLowerCase();
        const key = normalizeRecoveryKey(form.elements.key.value);
        const password = form.elements.password.value;
        if (!validNewPassword(password)) {
          setFormError(form, error, 'A jelszó 6–128 karakter legyen.', 'password');
          return;
        }
        if (password !== form.elements.confirm.value) {
          setFormError(form, error, 'A két új jelszó nem egyezik.', 'confirm');
          return;
        }
        const snapshot = localStorage.getItem(MEMBER_KEY);
        const account = getStoredAccount();
        const digest = await recoveryDigest(key || 'invalid-recovery-key');
        if (!form.isConnected || !modal.classList.contains('open')) return;
        if (!isValidEmail(email) || !key || !account || email !== account.email ||
            !account.recoveryKeyHash || account.recoveryKeyHash !== digest || !sameAccount(snapshot)) {
          setFormError(form, error, recoveryFailure);
          return;
        }
        const passwordHash = await hashPassword(password);
        if (!form.isConnected || !modal.classList.contains('open')) return;
        if (!sameAccount(snapshot)) {
          setFormError(form, error, recoveryFailure);
          return;
        }
        // Persist the new password and consume the one-time key atomically
        // in one storage record. Changing the session revision revokes old
        // browser-tab session markers; no automatic sign-in or download.
        const saved = await withMemberWrite(() => {
          if (!form.isConnected || !modal.classList.contains('open') || !sameAccount(snapshot)) return false;
          const { recoveryKeyHash, recoveryCreatedAt, ...rest } = account;
          localStorage.setItem(MEMBER_KEY, JSON.stringify({
            ...rest, passwordHash, sessionRevision: randomHex(), passwordChangedAt: new Date().toISOString()
          }));
          return true;
        });
        if (!form.isConnected || !modal.classList.contains('open')) return;
        if (!saved) {
          setFormError(form, error, recoveryFailure);
          return;
        }
        sessionStorage.removeItem(SESSION_KEY);
        updateAccountUI();
        showToast('Új jelszó beállítva. Lépj be, majd hozz létre új kulcsot.');
        openLogin();
      });
      return;
    }

    if (e.target.id === 'registration-form') {
      e.preventDefault();

      const form = e.target;
      const name = form.elements.name.value.trim();
      const email = form.elements.email.value.trim().toLowerCase();
      const password = form.elements.password.value;
      const consent = form.elements.consent.checked;
      const error = document.getElementById('registration-error');

      if (name.length < 2) {
        setFormError(form, error, 'Adj meg legalább 2 karakteres nevet.', 'name');
        return;
      }
      if (!isValidEmail(email)) {
        setFormError(form, error, 'Adj meg érvényes e-mail címet.', 'email');
        return;
      }
      if (password.length < 6) {
        setFormError(form, error, 'A jelszó legalább 6 karakter legyen.', 'password');
        return;
      }
      if (!consent) {
        setFormError(form, error, 'A helyi profil használatához szükséges a hozzájárulás.');
        return;
      }

      const passwordHash = await hashPassword(password);
      localStorage.setItem(MEMBER_KEY, JSON.stringify({
        name,
        email,
        passwordHash,
        registeredAt: new Date().toISOString()
      }));
      sessionStorage.setItem(SESSION_KEY, email);
      updateAccountUI();

      showToast('Regisztráció és belépés kész');
      if (pendingProtectedUrl) {
        continueProtected();
      } else {
        openAccountGateway();
      }
      return;
    }

    if (e.target.id === 'login-form') {
      e.preventDefault();

      const form = e.target;
      const email = form.elements.email.value.trim().toLowerCase();
      const password = form.elements.password.value;
      const error = document.getElementById('login-error');
      const account = getStoredAccount();

      if (!isValidEmail(email)) {
        error.textContent = 'Adj meg érvényes e-mail címet.';
        return;
      }

      if (!account) {
        setFormError(form, error, 'Ezen a böngészőn még nincs regisztrált fiók.');
        return;
      }
      if (email !== account.email) {
        setFormError(form, error, 'Az e-mail cím nem egyezik a regisztrált fiókkal.', 'email');
        return;
      }

      const passwordHash = await hashPassword(password);
      if (passwordHash !== account.passwordHash) {
        setFormError(form, error, 'Hibás jelszó.', 'password');
        return;
      }

      storeSession(account);
      updateAccountUI();
      showToast('Sikeres belépés');
      if (pendingProtectedUrl) {
        continueProtected();
      } else {
        openAccountGateway();
      }
    }
  });

  const dunePreviewBody = () =>
    (activeBeamNG1692 ? '<p><strong>Dune: Awakening 1.6.05.1 / 1.6.05.0 – előzetes magyarítás.</strong></p>' : '<p><strong>Dune: Awakening 1.6.0.0 – előzetes magyarítás.</strong></p>') +
    (activeBeamNG1692 ? '<p>Steam build: 27483329 (1.6.05.1) / 27415414 (1.6.05.0). A Windows/Linux HUB jelenlegi kiadása a két ellenőrzött buildet támogatja; minden más buildet elutasít. Az 55 515 angol forrásrekord megegyezik, a 46 972 magyarított/eltérő rekord és 8 543 változatlan/fallback megmaradt.</p>' : '<p>A korábbi előzetes csomag Steam buildje: 26983797.</p>') +
    '<p>A teljes játékbeli magyarítás továbbra sem igazolt. Az előző R16.10.2 kiadás Windowsos játékbeli magyar szövegeit felhasználói próba igazolta; az új HUB natív Windows és Linux telepítési/visszaállítási tesztje sikerült.</p>' +
    (activeDunePreview
      ? '<p>Az ellenőrzött új HUB ZIP letölthető.</p>'
      : '<p>A frissített csomag nyilvános ZIP-jének ellenőrzése még szükséges. A jelenlegi HUB-letöltés változatlan.</p>') +
    '<p><a href="https://github.com/hutoczky/GamesTech-Professional-HU/issues/1" target="_blank" rel="noopener noreferrer">Fejlesztési állapot</a></p>';

  document.querySelectorAll('[data-game]').forEach(card => {
    card.addEventListener('click', () => {
      const game = card.dataset.game;
      if (game === 'BeamNG.drive') {
        if (activeBeamNG1692) {
          openModal('BeamNG.drive – R99', '<p><strong>Steam build 27318751 • 30 343 magyarított szöveg.</strong> 1 213 szándékosan változatlan, 67 lezáratlan. A telepítő a felhasználói mappába ír, az eredeti játékfájlokat nem módosítja. Linuxos telepítési próba elvégezve; a HUB natív Windows-indítása ellenőrizve, a BeamNG Windowsos játékbeli teszt még nincs.</p>', downloadActions());
          return;
        }
        openModal('BeamNG.drive – R16.6', '<p><strong>6 399 / 30 810 magyarított rekord (20,77%).</strong> +2 703 új rekord; Proton és natív Linux mappafelismerés; az eredeti játékfájlok megmaradnak. Részleges fordítás; natív Windows és játékbeli teszt még nincs igazolva.</p>' + (activeBeamNGPreview ? '<p>Az ellenőrzött R16.6 ZIP letölthető.</p>' : '<p>A nyilvános R16.6 ZIP feltöltése még szükséges.</p>'), activeBeamNGPreview ? downloadActions() : '');
        return;
      }
      if (game === 'Subnautica 2') {
        openModal('Subnautica 2 – Tar Trek Hotfix 1',
          '<p><strong>Steam build 26960618 • 7 717 kulcs, 6 627 feldolgozva (85,88%), 1 090 feldolgozatlan.</strong></p>' +
          (activeSub2IoStore
            ? '<p><strong>R16.3 kísérleti IoStore betöltési javítás:</strong> PAK és ugyanazon build global.utoc/global.ucas kiegészítői. Játékbeli betöltés nincs igazolva, a játék indítása is meghiúsulhat. Hiba esetén használd a Visszaállítás funkciót.</p>'
            : '<p>Az R16.2 esetében a magyarítás betöltési hibáját jelezték. Az R16.3 kísérleti javítás publikálásának ellenőrzése még szükséges.</p>') +
          '<p>Az eredeti játékarchívumok nem módosulnak. A natív Windows-, FPS- és kooperatív teszt még nincs igazolva.</p>',
          activeSub2IoStore ? downloadActions() : '');
        return;
      }
      if (game === 'Dune: Awakening') {
        openModal(
          activeBeamNG1692 ? 'Dune: Awakening – 1.6.05.1' : 'Dune: Awakening – 1.6.0.0 (Blood and Ice)',
          dunePreviewBody(),
          activeDunePreview ? downloadActions() : ''
        );
        return;
      }
      openModal(
        game,
        '<p><strong>' + escapeHtml(game) + '</strong> a GamesTech Professional HU játékfordítási felület része.</p>' +
        '<p>A teljes Professional HUB kezeli a támogatott játékokat, a verziókat és a Windows/Linux telepítési folyamatot.</p>',
        downloadActions()
      );
    });
  });

  const handlers = {
    games: () => openModal('Játékfordítások és letöltések', downloadsBody(), downloadActions()),
    platforms: () => openModal(
      'Windows / Linux',
      '<p>A letölthető csomagok Windows és Linux környezetre készültek. A Professional HUB egy közös, univerzális felületet biztosít.</p>' +
      (accessMember() ? '<div class="member-status ok">✓ Regisztrált hozzáférés aktív.</div>' : '<div class="member-status locked">🔒 Letöltéshez regisztráció szükséges.</div>'),
      downloadActions()
    ),
    account: () => openAccountGateway(),
    community: () => openModal(
      'GamesTech közösség',
      '<p>A GamesTech Professional HU projekt letöltései és frissítései egy helyen érhetők el.</p>',
      protectedButton('Fordító HUB letöltése', activeHubUrl, true) +
      rulesButton('Terjesztési szabályok')
    ),
    support: () => openModal(
      'GamesTech támogatása',
      '<div class="support-card">' +
        '<div class="support-copy">' +
          '<span class="auth-kicker">ÖNKÉNTES TÁMOGATÁS</span>' +
          '<h3>Köszönöm, ha támogatod a GamesTech Professional HU fejlesztését.</h3>' +
          '<p>A támogatás teljesen önkéntes. A QR-kódot telefonról beolvashatod, vagy megnyithatod közvetlenül a Revolut támogatási linket.</p>' +
          '<div class="support-revtag">@jozsefywjv</div>' +
          '<p class="support-note">A Revolut.me hivatkozással Revolut-fiókból vagy támogatott bankkártyával is küldhető támogatás.</p>' +
        '</div>' +
        '<a class="support-qr" href="https://revolut.me/jozsefywjv" target="_blank" rel="noopener" aria-label="Revolut támogatás megnyitása">' +
          '<img src="assets/revolut-support.svg" alt="Revolut támogatási QR-kód – @jozsefywjv">' +
          '<small>QR-kód beolvasása</small>' +
        '</a>' +
      '</div>' +
      '<div class="support-secondary"><b>Hibát találtál?</b><span>A támogatástól függetlenül továbbra is küldhetsz hibajegyet.</span></div>',
      '<a class="primary support-pay" href="https://revolut.me/jozsefywjv" target="_blank" rel="noopener">Támogatás Revoluton</a>' +
      rulesButton('Titoktartás és terjesztési szabályok') +
      '<a href="' + REPO_URL + '/issues" target="_blank" rel="noopener">Hibajegy nyitása</a>'
    ),
    about: () => openModal(
      'GamesTech Professional HU',
      '<p>Prémium játékfordítások egy helyen. Ez a weboldal a FormatX/FormatXSuite projekttől teljesen különálló GamesTech projekt.</p>' +
      '<div class="member-status locked">🔒 A Fordító HUB letöltéséhez regisztráció szükséges.</div>',
      protectedButton('Fordító HUB letöltése', activeHubUrl, true) +
      rulesButton('Titoktartás és terjesztési szabályok')
    ),
    screenshots: () => openModal(
      'Képernyőképek',
      '<p>A referencia szerinti galéria interaktív területe aktív. A projekt következő iterációjában további valós játékbeli képek köthetők hozzá.</p>'
    ),
    previous: () => showToast('Előző galériakép'),
    next: () => showToast('Következő galériakép'),
    'news-dune': () => openModal(
      activeBeamNG1692 ? 'Dune: Awakening – 1.6.05.1' : 'Dune: Awakening – Blood and Ice (1.6.0.0)',
      dunePreviewBody(),
      activeDunePreview ? downloadActions() : ''
    ),
    'news-installer': () => openModal(
      'Új telepítő rendszer',
      '<p>A Windows/Linux univerzális '+escapeHtml(activeHubTitle)+' telepítő grafikus frissítéssel érhető el. Letöltéshez regisztráció szükséges.</p>',
      downloadActions()
    ),
    language: () => showToast('Magyar nyelv aktív'),
    search: () => {
      openModal(
        'Keresés',
        '<label for="site-search">Keresés a játékfordítások között</label>' +
        '<input id="site-search" autocomplete="off" placeholder="pl. Dune, Starfield, S.T.A.L.K.E.R.">'
      );
      const input = document.getElementById('site-search');
      input?.focus();
      input?.addEventListener('keydown', (e) => {
        if (e.key !== 'Enter') return;
        const q = input.value.trim().toLowerCase();
        if (!q) return;
        const games = ['Dune: Awakening','Starfield','Subnautica 2','BeamNG.drive','Helldivers II','S.T.A.L.K.E.R. 2','The Last of Us Part I'];
        const hit = games.find(g => g.toLowerCase().includes(q));
        showToast(hit ? 'Találat: ' + hit : 'Nincs találat: ' + input.value.trim());
      });
    }
  };

  document.querySelectorAll('[data-action]').forEach(el => {
    el.addEventListener('click', () => handlers[el.dataset.action]?.());
  });

  window.addEventListener('storage', (event) => {
    if (event.key === MEMBER_KEY || event.key === null) updateAccountUI();
  });
  updateAccountUI();
})();
