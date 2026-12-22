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
  // The R16.10 asset was independently verified before deployment. Keep that known-good public ZIP even if GitHub API is temporarily rate-limited.
  const stableHubUrl = "https://github.com/hutoczky/GamesTech-Professional-HU/releases/download/gamestech-hu-r16.10/GamesTech_HU_Professional_HUB_R16.10_WINDOWS_LINUX.zip";
  let activeHubUrl = stableHubUrl;
  let activeHubTitle = 'Professional Unified HUB R16.10';
  let activeHubDescription = "R16.10 • Windows + Linux • 15 játékprofil • Windows HUB válaszképességi javítása; natív Windows/Linux indítás ellenőrizve. BeamNG R99: 30 343 magyar rekord. A fordítás nem teljes; játékbeli teszt nem történt.";
  let activeDunePreview = true;
  let activeSub2Preview = true;
  let activeSub2IoStore = true;
  let activeBeamNGPreview = false;
  let activeBeamNG1692 = true;
  // Public manual download and latest.json now both point to the verified R16.10 release.
  const webDownload1610 = {"version":"2.0.34-r16.10-windows-responsive","file":"GamesTech_HU_Professional_HUB_R16.10_WINDOWS_LINUX.zip","url":"https://github.com/hutoczky/GamesTech-Professional-HU/releases/download/gamestech-hu-r16.10/GamesTech_HU_Professional_HUB_R16.10_WINDOWS_LINUX.zip","sha256":"c39a0d8229b2c408cf745c4bb004490668c1c770ca561039b1db6bdfd8fe73ae","size":202303872,"published":true,"preview":false,"notes":"R16.10 • Windows + Linux • 15 játékprofil • Windows HUB válaszképességi javítása; natív Windows/Linux indítás ellenőrizve. BeamNG R99: 30 343 magyar rekord. A fordítás nem teljes; játékbeli teszt nem történt."};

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
      activeBeamNG1692 = latest.url === webDownload1610.url && !release.prerelease;
      activeHubUrl = latest.url;
      activeDunePreview = activeBeamNG1692 || ['2.0.34-r16.1-preview','2.0.34-r16.2-preview','2.0.34-r16.3-preview','2.0.34-r16.6-preview'].includes(latest.version) && latest.preview === true;
      activeBeamNGPreview = latest.version === '2.0.34-r16.6-preview' && latest.preview === true;
      activeSub2IoStore = activeBeamNG1692 || ['2.0.34-r16.3-preview','2.0.34-r16.6-preview'].includes(latest.version) && latest.preview === true;
      activeSub2Preview = (latest.version === '2.0.34-r16.2-preview' && latest.preview === true) || activeSub2IoStore;
      activeHubTitle = activeBeamNG1692 ? 'Professional Unified HUB R16.10' : activeBeamNGPreview ? 'Professional Unified HUB R16.6 – BEAMNG ELŐZETES' : activeSub2IoStore ? 'Professional Unified HUB R16.3 – IOSTORE TESZT' : activeSub2Preview ? 'Professional Unified HUB R16.2 – ELŐZETES' : activeDunePreview ? 'Professional Unified HUB R16.1 – ELŐZETES' : (latest.version || '').includes('all-backends')
        ? 'Professional Unified HUB R14.4 – All Backends Fix'
        : 'Professional Unified HUB ' + (latest.version || '– aktuális kiadás');
      activeHubDescription = String(latest.notes || 'Windows + Linux • grafikus GamesTech fordító').slice(0, 240);
      document.querySelectorAll('button.protected-link[data-protected-url]').forEach(button => {
        if (decodeURIComponent(button.dataset.protectedUrl) === previous) {
          button.dataset.protectedUrl = encodeURIComponent(activeHubUrl);
        }
      });
      document.querySelectorAll('a[data-public-hub]').forEach(link => { link.href = activeHubUrl; });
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
  void updateHubLinkWhenPublished(webDownload1610).then(ready => {
    if (!ready) return updateHubLinkWhenPublished();
  });

  const modal = document.getElementById('modal');
  const title = document.getElementById('modal-title');
  const body = document.getElementById('modal-body');
  const actions = document.getElementById('modal-actions');
  const toast = document.querySelector('.toast');
  let toastTimer;
  let pendingProtectedUrl = '';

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
    return sessionEmail === account.email ? account : null;
  };

  const updateAccountUI = () => {
    const joinButton = document.querySelector('.top-join');
    if (!joinButton) return;

    const member = getMember();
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
    modal.classList.remove('open');
    modal.setAttribute('aria-hidden', 'true');
    document.body.style.overflow = '';
  };

  const protectedButton = (label, url, primary = false) =>
    '<button type="button" class="' + (primary ? 'primary ' : '') +
    'protected-link" data-protected-url="' + encodeURIComponent(url) + '">' +
    escapeHtml(label) + '</button>';

  const publicHubLink = () => '<a class="primary public-hub-link" data-public-hub href="' + escapeHtml(activeHubUrl) + '">Fordító HUB letöltése – nyilvános</a>';

  const downloadActions = () =>
    publicHubLink() +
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
    const member = getMember();
    const status = member
      ? '<div class="member-status ok">✓ Regisztrált hozzáférés aktív: <b>' + escapeHtml(member.name) + '</b></div>'
      : '<div class="member-status locked">A Fordító HUB bárki számára letölthető; a Modpackhoz regisztráció szükséges.</div>';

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

  const openAccountGateway = (targetUrl = '') => {
    pendingProtectedUrl = targetUrl || '';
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
        '<p class="auth-copy">A hozzáférés aktív ezen a böngészőn. A fordító HUB és a letöltések elérhetők.</p>',
        (pendingProtectedUrl
          ? '<button type="button" class="primary continue-protected">Folytatás</button>'
          : '') +
        '<button type="button" class="logout-member danger-ghost">Kijelentkezés</button>',
        'account-mode'
      );
      return;
    }

    openModal(
      'Csatlakozz a GamesTech közösséghez',
      '<div class="auth-welcome">' +
        '<span class="auth-kicker">GAMESTECH ACCESS</span>' +
        '<p>Regisztrálj új hozzáférést, vagy lépj be a már létrehozott fiókoddal.</p>' +
      '</div>' +
      '<div class="auth-choice-grid">' +
        '<button type="button" class="auth-choice primary-choice" data-auth-choice="register">' +
          '<span class="auth-choice-icon">＋</span><b>Regisztráció</b><small>Új GamesTech hozzáférés létrehozása</small><span class="choice-arrow">→</span>' +
        '</button>' +
        '<button type="button" class="auth-choice" data-auth-choice="login">' +
          '<span class="auth-choice-icon">↳</span><b>Belépés</b><small>Meglévő hozzáférés használata</small><span class="choice-arrow">→</span>' +
        '</button>' +
      '</div>',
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
        '<div class="local-security-note"><span class="note-dot"></span><p>Ez a webes verzió helyi böngészőprofilt használ. A jelszó nem olvasható szövegként kerül mentésre.</p></div>' +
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
        '<div class="local-security-note"><span class="note-dot"></span><p>A belépés ezen a statikus verzión azon a böngészőn működik, ahol a regisztráció történt.</p></div>' +
        '<p class="form-error" id="login-error" role="alert"></p>' +
      '</form>',
      '<button type="button" class="back-auth secondary-action">← Vissza</button>' +
      '<button type="submit" form="login-form" class="primary auth-submit">Belépés <span>→</span></button>',
      'auth-mode'
    );
  };

  const continueProtected = () => {
    if (!pendingProtectedUrl) return;
    const url = pendingProtectedUrl;
    pendingProtectedUrl = '';
    closeModal();
    window.open(url, '_blank', 'noopener,noreferrer');
  };

  const requireRegistration = (url) => {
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
      if (authChoice.dataset.authChoice === 'register') openRegistration();
      if (authChoice.dataset.authChoice === 'login') openLogin();
      return;
    }

    if (e.target.closest('.back-auth')) {
      openAccountGateway(pendingProtectedUrl);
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

  modal.addEventListener('submit', async (e) => {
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

      sessionStorage.setItem(SESSION_KEY, account.email);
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
    (activeBeamNG1692 ? '<p><strong>Dune: Awakening 1.6.05.0 – előzetes magyarítás.</strong></p>' : '<p><strong>Dune: Awakening 1.6.0.0 – előzetes magyarítás.</strong></p>') +
    (activeBeamNG1692 ? '<p>Steam build: 27415414. A magyarítás a Windows/Linux R16.10 HUB-csomag része; eltérő buildre nem települ.</p>' : '<p>A korábbi előzetes csomag Steam buildje: 26983797.</p>') +
    '<p>A teljes játékbeli magyarítás és a tényleges játékbeli Windows-futtatás még nem igazolt. A HUB natív Windows válaszképességi tesztje sikerült.</p>' +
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
          activeBeamNG1692 ? 'Dune: Awakening – 1.6.05.0' : 'Dune: Awakening – 1.6.0.0 (Blood and Ice)',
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
      (getMember() ? '<div class="member-status ok">✓ Regisztrált hozzáférés aktív.</div>' : '<div class="member-status locked">A Fordító HUB nyilvános, a Modpackhoz regisztráció szükséges.</div>'),
      downloadActions()
    ),
    account: () => openAccountGateway(),
    community: () => openModal(
      'GamesTech közösség',
      '<p>A GamesTech Professional HU projekt letöltései és frissítései egy helyen érhetők el.</p>',
      publicHubLink() +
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
      '<div class="member-status locked">A Fordító HUB regisztráció nélkül letölthető.</div>',
      publicHubLink() +
      rulesButton('Titoktartás és terjesztési szabályok')
    ),
    screenshots: () => openModal(
      'Képernyőképek',
      '<p>A referencia szerinti galéria interaktív területe aktív. A projekt következő iterációjában további valós játékbeli képek köthetők hozzá.</p>'
    ),
    previous: () => showToast('Előző galériakép'),
    next: () => showToast('Következő galériakép'),
    'news-dune': () => openModal(
      activeBeamNG1692 ? 'Dune: Awakening – 1.6.05.0' : 'Dune: Awakening – Blood and Ice (1.6.0.0)',
      dunePreviewBody(),
      activeDunePreview ? downloadActions() : ''
    ),
    'news-installer': () => openModal(
      'Új telepítő rendszer',
      '<p>A Windows/Linux univerzális R16.10 telepítő regisztráció nélkül letölthető. A Modpack hozzáférése változatlan.</p>',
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

  updateAccountUI();
})();
