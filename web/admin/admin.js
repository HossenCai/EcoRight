/* ============================================================
   EcoRight Control Room — admin logic
   ============================================================ */
(() => {
  'use strict';

  const TOKEN_KEY = 'ecoright_admin_token';
  const PAGE_SIZE = 25;

  const state = {
    token: sessionStorage.getItem(TOKEN_KEY) || '',
    apiBase: '',
    view: 'overview',
    dsOffset: 0,
    dsTotal: 0,
    rules: [],
    rulesGuidance: '',
    editingRuleId: '',
  };

  const $ = (sel, root = document) => root.querySelector(sel);
  const $$ = (sel, root = document) => Array.from(root.querySelectorAll(sel));

  const VIEW_META = {
    overview: { title: 'Overview', crumb: 'Dataset health at a glance' },
    traffic: { title: 'Traffic', crumb: 'Visitors, sources and conversion' },
    dataset: { title: 'Dataset', crumb: 'Training records, exports and deletion' },
    rules: { title: 'Rules', crumb: "Singapore's classification rule set" },
    system: { title: 'System', crumb: 'Runtime, storage and endpoints' },
  };

  /* ---------------- utilities ---------------- */

  function escapeHtml(value) {
    return String(value == null ? '' : value)
      .replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;')
      .replace(/"/g, '&quot;').replace(/'/g, '&#39;');
  }

  // Fetch protected images with headers; only local Blob URLs enter the DOM.
  function adminImageUrl(record) {
    const id = record && record.image ? record.image.file_id : '';
    return id ? `/api/admin/images/${encodeURIComponent(id)}` : '';
  }

  const imageRequests = new Map();
  const imageBlobs = new Map();

  function releaseImages(root = document) {
    for (const [image, controller] of imageRequests) {
      if (root.contains(image)) {
        controller.abort();
        imageRequests.delete(image);
      }
    }
    for (const [image, url] of imageBlobs) {
      if (root.contains(image)) {
        image.removeAttribute('src');
        URL.revokeObjectURL(url);
        imageBlobs.delete(image);
      }
    }
  }

  function loadImages(root) {
    for (const image of $$('img[data-admin-image]', root)) {
      const path = image.dataset.adminImage;
      if (!path) continue;
      const controller = new AbortController();
      const token = state.token;
      imageRequests.set(image, controller);
      (async () => {
        try {
          const response = await api(path, { signal: controller.signal });
          const blob = await response.blob();
          if (controller.signal.aborted || !image.isConnected || state.token !== token) return;
          const url = URL.createObjectURL(blob);
          imageBlobs.set(image, url);
          image.src = url;
        } catch (error) {
          if (error.name !== 'AbortError') image.alt = 'Image unavailable';
        } finally {
          imageRequests.delete(image);
        }
      })();
    }
  }

  function formatBytes(bytes) {
    const n = Number(bytes) || 0;
    if (n < 1024) return `${n} B`;
    if (n < 1024 * 1024) return `${(n / 1024).toFixed(1)} KB`;
    if (n < 1024 * 1024 * 1024) return `${(n / (1024 * 1024)).toFixed(1)} MB`;
    return `${(n / (1024 * 1024 * 1024)).toFixed(2)} GB`;
  }

  function formatDate(value) {
    const date = value ? new Date(value) : null;
    if (!date || Number.isNaN(date.getTime())) return '—';
    return date.toLocaleString('en-SG', { day: '2-digit', month: 'short', hour: '2-digit', minute: '2-digit' });
  }

  function toast(message) {
    const el = $('#toast');
    el.textContent = message;
    el.classList.add('show');
    clearTimeout(toast._timer);
    toast._timer = setTimeout(() => el.classList.remove('show'), 3000);
  }

  function categoryBadge(category) {
    const raw = String(category || '').toLowerCase();
    let cls = '';
    if (raw.includes('non') || raw.includes('不可回收')) cls = 'bad';
    else if (raw.includes('recycl') || raw.includes('可回收')) cls = 'blue';
    else if (raw.includes('garden') || raw.includes('花园')) cls = 'ok';
    else if (raw.includes('special') || raw.includes('特殊')) cls = 'warn';
    return `<span class="badge ${cls}">${escapeHtml(category || 'Unknown')}</span>`;
  }

  /* ---------------- api ---------------- */

  class ApiError extends Error {
    constructor(message, status) {
      super(message);
      this.status = status;
    }
  }

  async function api(path, options = {}) {
    const headers = { ...(options.headers || {}) };
    if (state.token) headers['X-Admin-Token'] = state.token;
    const response = await fetch(state.apiBase + path, { ...options, headers });
    if (!response.ok) {
      let message = `HTTP ${response.status}`;
      try {
        const data = await response.json();
        message = data.error || data.message || message;
      } catch { /* ignore */ }
      if (response.status === 401) showLogin();
      throw new ApiError(message, response.status);
    }
    return response;
  }

  async function apiJson(path, options = {}) {
    return (await api(path, options)).json();
  }

  /* ---------------- auth / shell ---------------- */

  function showLogin() {
    releaseImages();
    closeModal();
    $('#loginGate').hidden = false;
    $('#app').hidden = true;
  }

  function showApp() {
    $('#loginGate').hidden = true;
    $('#app').hidden = false;
  }

  async function tryEnter() {
    showApp();
    try {
      await loadOverview();
      return true;
    } catch (error) {
      if (error.status === 401) {
        showLogin();
        $('#loginError').textContent = 'Token rejected. Check ADMIN_TOKEN on the server.';
        return false;
      }
      showApp();
      toast(error.message || 'Could not reach the API');
      return true;
    }
  }

  function logout() {
    state.token = '';
    sessionStorage.removeItem(TOKEN_KEY);
    showLogin();
  }

  function bindLogin() {
    $('#loginForm').addEventListener('submit', async (event) => {
      event.preventDefault();
      const token = $('#tokenInput').value.trim();
      state.token = token;
      sessionStorage.setItem(TOKEN_KEY, token);
      $('#loginError').textContent = '';
      const ok = await tryEnter();
      if (!ok) sessionStorage.removeItem(TOKEN_KEY);
    });
  }

  /* ---------------- navigation ---------------- */

  function setView(view) {
    if (!VIEW_META[view]) return;
    state.view = view;
    $$('.panel-view').forEach((el) => { el.hidden = el.id !== `view-${view}`; });
    $$('.side-link').forEach((el) => {
      if (el.dataset.view === view) el.setAttribute('aria-current', 'page');
      else el.removeAttribute('aria-current');
    });
    $('#pageTitle').textContent = VIEW_META[view].title;
    $('#pageCrumb').textContent = VIEW_META[view].crumb;
    if (view === 'overview') loadOverview();
    if (view === 'traffic') loadTraffic();
    if (view === 'dataset') loadDataset();
    if (view === 'rules') loadRules();
    if (view === 'system') loadSystem();
  }

  function refreshCurrent() {
    setView(state.view);
  }

  /* ---------------- status ---------------- */

  async function checkHealth() {
    try {
      const response = await fetch(state.apiBase + '/health');
      const ok = response.ok;
      $('#statusDot').className = `status-dot ${ok ? 'ok' : 'bad'}`;
      $('#apiDot').className = `status-dot ${ok ? 'ok' : 'bad'}`;
      $('#statusText').textContent = ok ? 'API online' : 'API error';
      $('#apiLabel').textContent = state.apiBase.replace(/^https?:\/\//, '');
    } catch {
      $('#statusDot').className = 'status-dot bad';
      $('#apiDot').className = 'status-dot bad';
      $('#statusText').textContent = 'API unreachable';
      $('#apiLabel').textContent = state.apiBase.replace(/^https?:\/\//, '');
    }
  }

  /* ---------------- overview ---------------- */

  async function loadOverview() {
    const data = await apiJson('/api/admin/overview');
    const stats = data.stats || {};
    const system = data.system || {};

    $('#kpiRecords').textContent = stats.total_records ?? 0;
    $('#kpiRecordsSub').textContent = `${Object.keys(stats.by_month || {}).length} month(s) of data`;
    const consentPct = stats.total_records
      ? Math.round(((stats.consented_records || 0) / stats.total_records) * 100)
      : 0;
    $('#kpiConsent').textContent = `${consentPct}%`;
    $('#kpiConsentSub').textContent = `${stats.consented_records || 0} of ${stats.total_records || 0} records`;
    $('#kpiImages').textContent = stats.total_images ?? 0;
    $('#kpiImagesSub').textContent = formatBytes(stats.images_bytes);
    $('#kpiConfidence').textContent = `${Math.round((stats.avg_confidence || 0) * 100)}%`;
    $('#kpiConfidenceSub').textContent = `${stats.failed_records || 0} failed calls`;

    $('#kpiConversations').textContent = stats.total_conversations ?? 0;
    $('#kpiFeedback').textContent = stats.total_feedback ?? 0;
    $('#kpiFailures').textContent = stats.failed_records ?? 0;

    const recent = data.recent_records || [];
    $('#recentHint').textContent = `${recent.length} shown`;
    releaseImages($('#recentBody'));
    $('#recentBody').innerHTML = recent.length ? recent.map((record) => {
      const item = record.result && record.result.items && record.result.items[0];
      return `
        <tr>
          <td><img class="thumb" data-admin-image="${escapeHtml(adminImageUrl(record))}" alt="" loading="lazy"></td>
          <td><div class="truncate">${escapeHtml(item ? item.item : (record.user_input.text_query || '—'))}</div><div class="mono">${escapeHtml(record.record_id.slice(0, 12))}…</div></td>
          <td>${categoryBadge(item ? item.category : '—')}</td>
          <td><span class="badge">${escapeHtml(record.platform)}</span></td>
          <td class="mono">${escapeHtml(formatDate(record.created_at))}</td>
          <td><button class="btn btn-ghost btn-sm" data-record="${escapeHtml(record.record_id)}">View</button></td>
        </tr>`;
    }).join('') : '<tr><td colspan="6" class="empty">No records yet. Classify something first.</td></tr>';

    loadImages($('#recentBody'));
    $$('[data-record]', $('#recentBody')).forEach((btn) => {
      btn.addEventListener('click', () => showRecord(btn.dataset.record));
    });

    renderCategoryBars($('#categoryBars'), stats.by_category || {});
    $('#statusText').textContent = `API v${system.version || '?'} · ${system.rules_count || 0} rules`;
    $('#statusDot').className = 'status-dot ok';
    $('#apiDot').className = 'status-dot ok';
    $('#apiLabel').textContent = state.apiBase.replace(/^https?:\/\//, '');
  }

  function renderCategoryBars(container, counts) {
    const entries = Object.entries(counts).sort((a, b) => b[1] - a[1]);
    const total = entries.reduce((sum, [, n]) => sum + n, 0);
    if (!entries.length) {
      container.innerHTML = '<div class="empty">No classified items yet.</div>';
      return;
    }
    container.innerHTML = entries.map(([name, count]) => `
      <div class="bar-row">
        <span class="truncate">${escapeHtml(name)}</span>
        <span class="bar-track"><span class="bar-fill" style="width:${total ? Math.round((count / total) * 100) : 0}%"></span></span>
        <span class="bar-val">${count}</span>
      </div>`).join('');
  }

  /* ---------------- traffic ---------------- */

  function countBars(container, counts, emptyText = 'No page views in this window yet.') {
    const entries = Object.entries(counts || {}).sort((a, b) => b[1] - a[1]);
    if (!entries.length) {
      container.innerHTML = `<div class="empty">${escapeHtml(emptyText)}</div>`;
      return;
    }
    const max = entries[0][1] || 1;
    container.innerHTML = entries.map(([name, count]) => `
      <div class="bar-row">
        <span class="truncate" title="${escapeHtml(name)}">${escapeHtml(name)}</span>
        <span class="bar-track"><span class="bar-fill" style="width:${Math.round((count / max) * 100)}%"></span></span>
        <span class="bar-val">${Number(count).toLocaleString()}</span>
      </div>`).join('');
  }

  function renderTrafficDays(days) {
    const container = $('#trafficDays');
    if (!days.some((day) => day.pageviews > 0)) {
      container.innerHTML = '<div class="empty">No page views in this window yet. The web app, ecoright.net and the mobile app start reporting as soon as they run this version.</div>';
      return;
    }
    const max = Math.max(...days.map((day) => day.pageviews), 1);
    container.innerHTML = days.map((day) => `
      <div class="bar-row compact" title="${escapeHtml(day.date)} — ${day.pageviews} views, ${day.visitors} visitors">
        <span class="truncate">${escapeHtml(day.date.slice(5))}</span>
        <span class="bar-track"><span class="bar-fill" style="width:${Math.round((day.pageviews / max) * 100)}%"></span></span>
        <span class="bar-val">${Number(day.pageviews).toLocaleString()}</span>
      </div>`).join('');
  }

  async function loadTraffic() {
    const days = $('#trafficRange').value || '30';
    try {
      const data = await apiJson(`/api/admin/traffic?days=${encodeURIComponent(days)}`);
      const pageviews = Number(data.pageviews) || 0;
      const rate = Number(data.classify_rate) || 0;

      $('#tPageviews').textContent = pageviews.toLocaleString();
      $('#tPageviewsSub').textContent = `last ${data.days || days} days`;
      $('#tVisitors').textContent = (Number(data.visitors) || 0).toLocaleString();
      $('#tClassify').textContent = (Number(data.classifications) || 0).toLocaleString();
      $('#tRate').textContent = pageviews ? `${Math.round(rate * 100)}%` : '—';

      renderTrafficDays(data.by_day || []);
      countBars($('#trafficReferrers'), data.by_referrer);
      countBars($('#trafficCountries'), data.by_country);
      countBars($('#trafficDevices'), data.by_device);
      countBars($('#trafficPlatforms'), data.by_platform);
      countBars($('#trafficLanguages'), data.by_language);
      countBars($('#trafficPaths'), data.by_path);
      countBars($('#trafficEvents'), data.by_event, 'No named events yet.');
    } catch (error) {
      $('#trafficDays').innerHTML = `<div class="empty">${escapeHtml(error.message)}</div>`;
    }
  }

  /* ---------------- dataset ---------------- */

  async function loadDataset() {
    const params = new URLSearchParams();
    params.set('limit', String(PAGE_SIZE));
    params.set('offset', String(state.dsOffset));
    const from = $('#dsFrom').value;
    const to = $('#dsTo').value;
    const platform = $('#dsPlatform').value;
    if (from) params.set('from', from);
    if (to) params.set('to', to);
    if (platform) params.set('platform', platform);
    if ($('#dsConsent').checked) params.set('consent_only', 'true');

    releaseImages($('#dsBody'));
    $('#dsBody').innerHTML = '<tr><td colspan="9" class="empty">Loading…</td></tr>';
    try {
      const data = await apiJson(`/api/admin/dataset/records?${params.toString()}`);
      const records = data.records || [];
      state.dsTotal = data.total || 0;
      $('#dsCount').textContent = `${data.total} record(s)`;
      $('#dsPage').textContent = `Showing ${state.dsOffset + 1}–${Math.min(state.dsOffset + records.length, data.total)} of ${data.total}`;
      $('#dsPrev').disabled = state.dsOffset === 0;
      $('#dsNext').disabled = state.dsOffset + PAGE_SIZE >= data.total;

      $('#dsBody').innerHTML = records.length ? records.map((record) => {
        const item = record.result && record.result.items && record.result.items[0];
        const question = record.user_input && record.user_input.text_query;
        return `
          <tr>
            <td><img class="thumb" data-admin-image="${escapeHtml(adminImageUrl(record))}" alt="" loading="lazy"></td>
            <td class="mono">${escapeHtml(record.record_id.slice(0, 10))}…</td>
            <td><div class="truncate">${escapeHtml(item ? item.item : '—')}</div>${question ? `<div class="mono truncate">“${escapeHtml(question)}”</div>` : ''}</td>
            <td>${categoryBadge(item ? item.category : '—')}</td>
            <td>${Math.round((record.result ? record.result.avg_confidence : 0) * 100)}%</td>
            <td><span class="badge">${escapeHtml(record.platform)}</span></td>
            <td>${record.training_consent ? '<span class="badge ok">yes</span>' : '<span class="badge bad">no</span>'}</td>
            <td class="mono">${escapeHtml(formatDate(record.created_at))}</td>
            <td style="white-space:nowrap">
              <button class="btn btn-ghost btn-sm" data-view="${escapeHtml(record.record_id)}">View</button>
              <button class="btn btn-danger btn-sm" data-del="${escapeHtml(record.record_id)}">Delete</button>
            </td>
          </tr>`;
      }).join('') : '<tr><td colspan="9" class="empty">No records match these filters.</td></tr>';

      loadImages($('#dsBody'));
      $$('[data-view]', $('#dsBody')).forEach((btn) => {
        btn.addEventListener('click', () => showRecord(btn.dataset.view));
      });
      $$('[data-del]', $('#dsBody')).forEach((btn) => {
        btn.addEventListener('click', () => deleteRecord(btn.dataset.del));
      });
    } catch (error) {
      $('#dsBody').innerHTML = `<tr><td colspan="9" class="empty">${escapeHtml(error.message)}</td></tr>`;
    }
  }

  async function showRecord(recordId) {
    try {
      const data = await apiJson(`/api/admin/dataset/records/${encodeURIComponent(recordId)}`);
      const record = data.record;
      const item = record.result && record.result.items && record.result.items[0];
      const imageUrl = adminImageUrl(record);

      openModal(
        item ? item.item : 'Record',
        record.record_id,
        `
        <img class="modal-img" data-admin-image="${escapeHtml(imageUrl)}" alt="">
        <div class="stack" style="margin-bottom:14px">
          <div class="stack-row"><span class="muted">Category</span><span>${categoryBadge(item ? item.category : '—')}</span></div>
          <div class="stack-row"><span class="muted">Bin</span><span>${escapeHtml(item ? item.bin : '—')}</span></div>
          <div class="stack-row"><span class="muted">Confidence</span><span>${Math.round((record.result ? record.result.avg_confidence : 0) * 100)}%</span></div>
          <div class="stack-row"><span class="muted">Platform / language</span><span>${escapeHtml(record.platform)} · ${escapeHtml(record.language)}</span></div>
          <div class="stack-row"><span class="muted">Consent</span><span>${record.training_consent ? 'granted' : 'withheld'}</span></div>
          <div class="stack-row"><span class="muted">Created</span><span>${escapeHtml(formatDate(record.created_at))}</span></div>
          <div class="stack-row"><span class="muted">Session</span><span class="mono">${escapeHtml(record.session_id)}</span></div>
        </div>
        ${record.user_input && record.user_input.text_query ? `<p style="font-size:0.86rem"><strong>Question:</strong> ${escapeHtml(record.user_input.text_query)}</p>` : ''}
        ${record.result && record.result.items && record.result.items.length ? record.result.items.map((r) => `
          <div class="card" style="margin-bottom:10px;background:var(--panel-2)">
            <div style="display:flex;justify-content:space-between;gap:10px;align-items:center">
              <strong>${escapeHtml(r.item)} <span class="muted" style="font-weight:400">${escapeHtml(r.item_zh || '')}</span></strong>
              ${categoryBadge(r.category)}
            </div>
            <p style="font-size:0.8rem;color:var(--muted);margin:8px 0 0">${escapeHtml(r.reason)}</p>
          </div>`).join('') : ''}
        <details><summary>LLM prompt</summary><pre class="json">${escapeHtml(record.llm.prompt || '(not stored)')}</pre></details>
        <details><summary>Raw model response</summary><pre class="json">${escapeHtml(record.llm.raw_response || '(not stored)')}</pre></details>
        <details><summary>Full record JSON</summary><pre class="json">${escapeHtml(JSON.stringify(record, null, 2))}</pre></details>
        <button class="btn btn-danger btn-sm" id="modalDelete" style="margin-top:14px">Delete this record</button>
        `
      );
      const btn = $('#modalDelete');
      if (btn) {
        btn.addEventListener('click', async () => {
          closeModal();
          await deleteRecord(record.record_id);
        });
      }
    } catch (error) {
      toast(error.message);
    }
  }

  async function deleteRecord(recordId) {
    if (!confirm('Delete this record permanently? The JSONL line will be removed. The image sidecar is not deleted here.')) return;
    try {
      await api(`/api/admin/dataset/records/${encodeURIComponent(recordId)}`, { method: 'DELETE' });
      toast('Record deleted');
      loadDataset();
    } catch (error) {
      toast(error.message);
    }
  }

  async function exportDataset(format) {
    const params = new URLSearchParams({ format });
    const from = $('#dsFrom').value;
    const to = $('#dsTo').value;
    if (from) params.set('from', from);
    if (to) params.set('to', to);

    try {
      const response = await fetch(`${state.apiBase}/api/admin/dataset/export?${params.toString()}`, {
        headers: state.token ? { 'X-Admin-Token': state.token } : {},
      });
      if (!response.ok) throw new Error(`HTTP ${response.status}`);
      const blob = await response.blob();
      const url = URL.createObjectURL(blob);
      const a = document.createElement('a');
      a.href = url;
      a.download = `ecoright-dataset-${new Date().toISOString().slice(0, 10)}.${format === 'json' ? 'json' : 'jsonl'}`;
      a.click();
      URL.revokeObjectURL(url);
      toast(`Exported ${response.headers.get('x-record-count') || ''} records`);
    } catch (error) {
      toast(`Export failed: ${error.message}`);
    }
  }

  /* ---------------- rules ---------------- */

  const RULE_CATEGORIES = [
    ['Recyclable', 'Recyclable'],
    ['NonRecyclable', 'Non-recyclable'],
    ['GardenWaste', 'Garden waste'],
    ['SpecialWaste', 'Special waste'],
    ['Unknown', 'Unknown'],
  ];

  function categoryOptions(selected) {
    return RULE_CATEGORIES.map(([value, label]) =>
      `<option value="${value}"${value === selected ? ' selected' : ''}>${label}</option>`).join('');
  }

  function ruleCategoryLabel(category) {
    const match = RULE_CATEGORIES.find(([value]) => value === category);
    return match ? match[1] : (category || 'Unknown');
  }

  function conditionRowHtml(condition) {
    const name = escapeHtml(condition && condition.name ? condition.name : '');
    const description = escapeHtml(condition && condition.description ? condition.description : '');
    return `<div class="cond-row">
      <input class="input" data-cond-name value="${name}" placeholder="Condition name">
      <input class="input" data-cond-desc value="${description}" placeholder="Description (optional)">
      <button class="btn btn-ghost btn-sm" type="button" data-cond-remove aria-label="Remove condition">✕</button>
    </div>`;
  }

  async function loadRules() {
    $('#rulesBody').innerHTML = '<tr><td colspan="5" class="empty">Loading…</td></tr>';
    try {
      const data = await apiJson('/api/admin/rules');
      state.rules = data.rules || [];
      state.rulesGuidance = data.guidance || '';
      $('#rulesGuidance').value = state.rulesGuidance;
      const saved = data.updated_at ? ` · saved ${formatDate(data.updated_at)}` : ' · bundled defaults';
      $('#rulesCount').textContent = `${data.rules_count || state.rules.length} rules${saved}`;
      renderRules(state.rules);
    } catch (error) {
      $('#rulesBody').innerHTML = `<tr><td colspan="5" class="empty">${escapeHtml(error.message)}</td></tr>`;
    }
  }

  function renderRules(rules) {
    const search = ($('#rulesSearch').value || '').toLowerCase();
    const filtered = rules.filter((rule) => {
      if (!search) return true;
      const haystack = [
        rule.item_name,
        rule.item_name_en,
        rule.outcome && rule.outcome.bin,
        rule.outcome && rule.outcome.category,
      ].filter(Boolean).join(' ').toLowerCase();
      return haystack.includes(search);
    });

    $('#rulesBody').innerHTML = filtered.length ? filtered.map((rule) => `
      <tr>
        <td><div class="rule-item">${escapeHtml(rule.item_name)}${rule.item_name_en ? `<small>${escapeHtml(rule.item_name_en)}</small>` : ''}</div></td>
        <td>${categoryBadge(ruleCategoryLabel(rule.outcome && rule.outcome.category))}</td>
        <td>${escapeHtml(rule.outcome && rule.outcome.bin)}</td>
        <td>${rule.conditions ? rule.conditions.length : 0}</td>
        <td class="rule-actions">
          <button class="btn btn-ghost btn-sm" data-edit="${escapeHtml(rule.id)}">Edit</button>
          <button class="btn btn-danger btn-sm" data-delete="${escapeHtml(rule.id)}">Delete</button>
        </td>
      </tr>`).join('') : '<tr><td colspan="5" class="empty">No rules match.</td></tr>';

    $$('#rulesBody [data-edit]').forEach((button) => {
      button.addEventListener('click', () => openRuleForm(button.dataset.edit));
    });
    $$('#rulesBody [data-delete]').forEach((button) => {
      button.addEventListener('click', () => deleteRule(button.dataset.delete));
    });
  }

  function ruleFormHtml(rule) {
    const outcome = (rule && rule.outcome) || {};
    const title = rule ? `Edit rule · ${rule.item_name}` : 'A new item and its conditions';
    return {
      title: rule ? 'Edit rule' : 'Add rule',
      subtitle: title,
      html: `
        <div class="form-grid">
          <div class="field"><label class="label" for="ruleItemName">Item name (Chinese)</label><input class="input" id="ruleItemName" value="${escapeHtml(rule ? rule.item_name : '')}" placeholder="塑料瓶"></div>
          <div class="field"><label class="label" for="ruleItemNameEn">English name (optional)</label><input class="input" id="ruleItemNameEn" value="${escapeHtml(rule && rule.item_name_en ? rule.item_name_en : '')}" placeholder="Plastic Bottle"></div>
          <div class="field"><label class="label" for="ruleCategory">Category</label><select class="input" id="ruleCategory">${categoryOptions(outcome.category || 'Recyclable')}</select></div>
          <div class="field"><label class="label" for="ruleBin">Bin</label><input class="input" id="ruleBin" value="${escapeHtml(outcome.bin || '')}" placeholder="蓝色桶"></div>
          <div class="field full"><label class="label">Conditions</label><div id="ruleConditions"></div><button class="btn btn-ghost btn-sm" id="ruleAddCondition" type="button">Add condition</button></div>
          <div class="field full"><label class="label" for="ruleReasonEn">Reason (EN)</label><input class="input" id="ruleReasonEn" value="${escapeHtml(outcome.reason_en || '')}"></div>
          <div class="field full"><label class="label" for="ruleReasonZh">Reason (ZH)</label><input class="input" id="ruleReasonZh" value="${escapeHtml(outcome.reason_zh || '')}"></div>
          <div class="field"><label class="label" for="ruleInstructionsEn">Instructions (EN)</label><input class="input" id="ruleInstructionsEn" value="${escapeHtml(outcome.instructions_en || '')}"></div>
          <div class="field"><label class="label" for="ruleInstructionsZh">Instructions (ZH)</label><input class="input" id="ruleInstructionsZh" value="${escapeHtml(outcome.instructions_zh || '')}"></div>
        </div>
        <div class="form-error" id="ruleFormError"></div>
        <div class="form-actions">
          ${rule ? '<button class="btn btn-danger" id="ruleDelete" type="button">Delete</button>' : ''}
          <button class="btn btn-ghost" id="ruleCancel" type="button">Cancel</button>
          <button class="btn btn-primary" id="ruleSave" type="button">Save rule</button>
        </div>`,
    };
  }

  function openRuleForm(id) {
    const rule = id ? (state.rules || []).find((item) => item.id === id) : null;
    state.editingRuleId = id || '';

    const form = ruleFormHtml(rule);
    openModal(form.title, form.subtitle, form.html);

    const conditions = $('#ruleConditions');
    const initial = rule && rule.conditions && rule.conditions.length
      ? rule.conditions
      : [{ name: '', description: '' }];
    conditions.innerHTML = initial.map(conditionRowHtml).join('');

    $('#ruleAddCondition').addEventListener('click', () => {
      conditions.insertAdjacentHTML('beforeend', conditionRowHtml({}));
    });
    conditions.addEventListener('click', (event) => {
      const button = event.target.closest('[data-cond-remove]');
      if (button) button.closest('.cond-row').remove();
    });
    $('#ruleCancel').addEventListener('click', closeModal);
    $('#ruleSave').addEventListener('click', saveRule);

    const deleteButton = $('#ruleDelete');
    if (deleteButton) {
      deleteButton.addEventListener('click', () => {
        closeModal();
        deleteRule(id);
      });
    }
  }

  function collectRuleForm() {
    const conditions = $$('#ruleConditions .cond-row').map((row) => ({
      name: row.querySelector('[data-cond-name]').value.trim(),
      description: row.querySelector('[data-cond-desc]').value.trim(),
    })).filter((condition) => condition.name);

    return {
      id: state.editingRuleId || '',
      item_name: $('#ruleItemName').value.trim(),
      item_name_en: $('#ruleItemNameEn').value.trim() || null,
      conditions,
      outcome: {
        category: $('#ruleCategory').value,
        bin: $('#ruleBin').value.trim(),
        reason_en: $('#ruleReasonEn').value.trim(),
        reason_zh: $('#ruleReasonZh').value.trim(),
        instructions_en: $('#ruleInstructionsEn').value.trim() || null,
        instructions_zh: $('#ruleInstructionsZh').value.trim() || null,
      },
    };
  }

  async function saveRule() {
    const rule = collectRuleForm();
    const error = $('#ruleFormError');
    if (!rule.item_name) {
      error.textContent = 'Item name is required.';
      return;
    }
    if (!rule.outcome.bin) {
      error.textContent = 'Bin is required.';
      return;
    }

    const button = $('#ruleSave');
    button.disabled = true;
    try {
      if (state.editingRuleId) {
        await apiJson(`/api/admin/rules/${encodeURIComponent(state.editingRuleId)}`, {
          method: 'PUT',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify(rule),
        });
      } else {
        await apiJson('/api/admin/rules', {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify(rule),
        });
      }
      closeModal();
      toast('Rule saved — applies to the next classification');
      await loadRules();
    } catch (err) {
      error.textContent = err.message;
      button.disabled = false;
    }
  }

  async function deleteRule(id) {
    const rule = (state.rules || []).find((item) => item.id === id);
    if (!rule) return;
    if (!window.confirm(`Delete the rule for "${rule.item_name}"?`)) return;

    try {
      await apiJson(`/api/admin/rules/${encodeURIComponent(id)}`, { method: 'DELETE' });
      toast('Rule deleted');
      await loadRules();
    } catch (err) {
      toast(`Delete failed: ${err.message}`);
    }
  }

  async function saveGuidance() {
    const guidance = $('#rulesGuidance').value;
    const status = $('#rulesGuidanceState');
    status.textContent = 'Saving…';
    try {
      await apiJson('/api/admin/rules/guidance', {
        method: 'PUT',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ guidance }),
      });
      state.rulesGuidance = guidance;
      status.textContent = 'Saved — applies to the next classification';
      toast('Guidance saved');
    } catch (err) {
      status.textContent = err.message;
    }
  }

  async function reloadRules() {
    try {
      await apiJson('/api/admin/rules/reload', { method: 'POST' });
      toast('Rules reloaded from disk');
      await loadRules();
    } catch (err) {
      toast(`Reload failed: ${err.message}`);
    }
  }

  async function exportRules() {
    try {
      const response = await api('/api/admin/rules/export');
      const blob = await response.blob();
      const url = URL.createObjectURL(blob);
      const link = document.createElement('a');
      link.href = url;
      link.download = `ecoright-rules-${new Date().toISOString().slice(0, 10)}.json`;
      link.click();
      URL.revokeObjectURL(url);
      toast(`Exported ${state.rules.length} rules`);
    } catch (err) {
      toast(`Export failed: ${err.message}`);
    }
  }

  function openImport() {
    openModal('Import rules', 'JSON document with rules and optional guidance', `
      <p class="hint" style="margin-top:0">Choose an exported JSON file or paste it below. <strong>Replace</strong> swaps the whole rule set; <strong>Merge</strong> keeps existing rules and adds or updates by ID.</p>
      <div class="field"><label class="label" for="rulesImportFile">File</label><input class="input" id="rulesImportFile" type="file" accept="application/json,.json"></div>
      <div class="field" style="margin-top:10px"><label class="label" for="rulesImportText">JSON</label><textarea class="input textarea" id="rulesImportText" rows="12" spellcheck="false" placeholder='{"rules": [...], "guidance": "..."}'></textarea></div>
      <div class="field" style="margin-top:10px"><label class="label" for="rulesImportMode">Mode</label><select class="input" id="rulesImportMode"><option value="replace">Replace all rules</option><option value="merge">Merge into existing rules</option></select></div>
      <div class="form-error" id="rulesImportError"></div>
      <div class="form-actions"><button class="btn btn-ghost" id="rulesImportCancel" type="button">Cancel</button><button class="btn btn-primary" id="rulesImportRun" type="button">Import</button></div>`);

    $('#rulesImportFile').addEventListener('change', async (event) => {
      const file = event.target.files && event.target.files[0];
      if (file) $('#rulesImportText').value = await file.text();
    });
    $('#rulesImportCancel').addEventListener('click', closeModal);
    $('#rulesImportRun').addEventListener('click', importRules);
  }

  async function importRules() {
    const error = $('#rulesImportError');
    const text = $('#rulesImportText').value.trim();
    if (!text) {
      error.textContent = 'Paste a JSON document or choose a file.';
      return;
    }

    let document;
    try {
      document = JSON.parse(text);
    } catch (err) {
      error.textContent = `Invalid JSON: ${err.message}`;
      return;
    }

    const mode = $('#rulesImportMode').value;
    const button = $('#rulesImportRun');
    button.disabled = true;
    try {
      const data = await apiJson(`/api/admin/rules/import?mode=${encodeURIComponent(mode)}`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify(document),
      });
      closeModal();
      toast(`Imported ${data.rules_count} rules (${data.mode})`);
      await loadRules();
    } catch (err) {
      error.textContent = err.message;
      button.disabled = false;
    }
  }

  async function openBulkEditor() {
    try {
      const data = await apiJson('/api/admin/rules');
      const document = { version: 1, guidance: data.guidance || '', rules: data.rules || [] };
      openModal('Bulk editor', 'Edit the whole rule document as JSON', `
        <p class="hint" style="margin-top:0">Saving replaces the entire rule set and guidance. Export first if you want a backup.</p>
        <textarea class="input textarea" id="rulesBulkText" rows="20" spellcheck="false">${escapeHtml(JSON.stringify(document, null, 2))}</textarea>
        <div class="form-error" id="rulesBulkError"></div>
        <div class="form-actions"><button class="btn btn-ghost" id="rulesBulkCancel" type="button">Cancel</button><button class="btn btn-primary" id="rulesBulkSave" type="button">Save all</button></div>`);

      $('#rulesBulkCancel').addEventListener('click', closeModal);
      $('#rulesBulkSave').addEventListener('click', saveBulkEditor);
    } catch (err) {
      toast(`Could not load rules: ${err.message}`);
    }
  }

  async function saveBulkEditor() {
    const error = $('#rulesBulkError');
    let document;
    try {
      document = JSON.parse($('#rulesBulkText').value);
    } catch (err) {
      error.textContent = `Invalid JSON: ${err.message}`;
      return;
    }

    const button = $('#rulesBulkSave');
    button.disabled = true;
    try {
      const data = await apiJson('/api/admin/rules', {
        method: 'PUT',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify(document),
      });
      closeModal();
      toast(`Saved ${data.rules_count} rules`);
      await loadRules();
    } catch (err) {
      error.textContent = err.message;
      button.disabled = false;
    }
  }

  /* ---------------- system ---------------- */

  async function loadSystem() {
    try {
      const info = await apiJson('/api/admin/system');
      const pool = info.llm_pool || null;
      const active = pool ? pool.endpoints.filter((e) => e.enabled).length : 0;
      const modelLabel = pool
        ? `pool · ${active}/${pool.endpoints.length} active`
        : info.llm_model;
      $('#systemStack').innerHTML = `
        <div class="stack-row"><span class="muted">Name</span><span>${escapeHtml(info.name)}</span></div>
        <div class="stack-row"><span class="muted">Version</span><span class="mono">${escapeHtml(info.version)}</span></div>
        <div class="stack-row"><span class="muted">Uptime</span><span>${Math.floor(info.uptime_seconds / 60)} min</span></div>
        <div class="stack-row"><span class="muted">LLM provider</span><span class="mono">${escapeHtml(info.llm_provider)}</span></div>
        <div class="stack-row"><span class="muted">Model</span><span class="mono">${escapeHtml(modelLabel)}</span></div>
        <div class="stack-row"><span class="muted">Rules loaded</span><span>${info.rules_count}</span></div>
        <div class="stack-row"><span class="muted">Data directory</span><span class="mono">${escapeHtml(info.data_dir)}</span></div>
        <div class="stack-row"><span class="muted">Admin auth</span><span>${info.admin_auth_enabled ? '<span class="badge ok">enabled</span>' : '<span class="badge warn">disabled</span>'}</span></div>
        <div class="stack-row"><span class="muted">Dataset schema</span><span class="mono">${escapeHtml(info.dataset_schema_version)}</span></div>`;
      renderPool(pool);
    } catch (error) {
      $('#systemStack').innerHTML = `<div class="empty">${escapeHtml(error.message)}</div>`;
      $('#poolCard').hidden = true;
    }
  }

  /* ---------------- model services ---------------- */

  function renderPool(pool) {
    const card = $('#poolCard');
    if (!pool) {
      card.hidden = true;
      return;
    }
    card.hidden = false;
    const active = pool.endpoints.filter((e) => e.enabled).length;
    $('#poolHint').textContent = pool.manual
      ? `manual · ${active} of ${pool.endpoints.length} in rotation`
      : `auto · ${pool.strategy} · ${pool.endpoints.length} services`;

    $('#poolList').innerHTML = pool.endpoints.map((endpoint) => {
      const status = !endpoint.enabled
        ? '<span class="badge">off</span>'
        : endpoint.available
          ? '<span class="badge ok">live</span>'
          : '<span class="badge warn">cooling</span>';
      const parts = [`${endpoint.requests} req`];
      if (endpoint.errors) parts.push(`${endpoint.errors} err`);
      if (endpoint.avg_latency_ms) parts.push(`${(endpoint.avg_latency_ms / 1000).toFixed(1)}s`);
      return `
        <label class="pool-row ${endpoint.enabled ? '' : 'is-off'}">
          <input type="checkbox" data-ep="${escapeHtml(endpoint.name)}" ${endpoint.enabled ? 'checked' : ''}>
          <span class="pool-name">${escapeHtml(endpoint.name)}</span>
          <span class="pool-model mono">${escapeHtml(endpoint.model)}</span>
          ${status}
          <span class="pool-stat">${escapeHtml(parts.join(' · '))}</span>
        </label>`;
    }).join('');

    $$('#poolList input').forEach((input) => {
      input.addEventListener('change', () => {
        input.closest('.pool-row').classList.toggle('is-off', !input.checked);
      });
    });
  }

  async function savePool(names) {
    try {
      const data = await apiJson('/api/admin/llm/pool', {
        method: 'PUT',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ enabled: names }),
      });
      renderPool(data.pool);
      loadSystem();
      toast(names.length ? `Using ${names.length} model service(s)` : 'Pool back to automatic selection');
    } catch (error) {
      toast(error.message);
    }
  }

  function applyPoolSelection() {
    const boxes = $$('#poolList input');
    if (!boxes.length) return;
    const checked = boxes.filter((box) => box.checked).map((box) => box.dataset.ep);
    if (!checked.length) {
      toast('Keep at least one model service in rotation');
      return;
    }
    // All of them ticked is the same as the default: hand the choice back to
    // the strategy so the console does not pin an equivalent manual selection.
    savePool(checked.length === boxes.length ? [] : checked);
  }

  /* ---------------- modal ---------------- */

  function openModal(title, sub, html) {
    releaseImages($('#modalBody'));
    $('#modalTitle').textContent = title;
    $('#modalSub').textContent = sub || '';
    $('#modalBody').innerHTML = html;
    loadImages($('#modalBody'));
    $('#modal').classList.add('open');
    $('#modal').setAttribute('aria-hidden', 'false');
  }

  function closeModal() {
    releaseImages($('#modalBody'));
    $('#modalBody').innerHTML = '';
    $('#modal').classList.remove('open');
    $('#modal').setAttribute('aria-hidden', 'true');
  }

  /* ---------------- events ---------------- */

  function bindEvents() {
    $$('.side-link').forEach((el) => el.addEventListener('click', () => setView(el.dataset.view)));
    $('#refreshBtn').addEventListener('click', refreshCurrent);
    $('#logoutBtn').addEventListener('click', logout);
    $('#trafficRange').addEventListener('change', loadTraffic);

    $('#dsApply').addEventListener('click', () => { state.dsOffset = 0; loadDataset(); });
    $('#dsPrev').addEventListener('click', () => {
      state.dsOffset = Math.max(0, state.dsOffset - PAGE_SIZE);
      loadDataset();
    });
    $('#dsNext').addEventListener('click', () => {
      state.dsOffset += PAGE_SIZE;
      loadDataset();
    });
    $('#dsExportJsonl').addEventListener('click', () => exportDataset('jsonl'));
    $('#dsExportJson').addEventListener('click', () => exportDataset('json'));

    $('#rulesRefresh').addEventListener('click', reloadRules);
    $('#rulesSearch').addEventListener('input', () => renderRules(state.rules || []));
    $('#ruleAdd').addEventListener('click', () => openRuleForm());
    $('#rulesImport').addEventListener('click', openImport);
    $('#rulesExport').addEventListener('click', exportRules);
    $('#rulesBulk').addEventListener('click', openBulkEditor);
    $('#rulesGuidanceSave').addEventListener('click', saveGuidance);

    $('#poolSave').addEventListener('click', applyPoolSelection);
    $('#poolAuto').addEventListener('click', () => savePool([]));

    $('#modalClose').addEventListener('click', closeModal);
    $('#modal').addEventListener('click', (event) => {
      if (event.target === $('#modal')) closeModal();
    });
    document.addEventListener('keydown', (event) => {
      if (event.key === 'Escape') closeModal();
    });
  }

  /* ---------------- init ---------------- */

  async function init() {
    state.apiBase = window.location.origin;
    bindLogin();
    bindEvents();
    checkHealth();
    setInterval(checkHealth, 30000);

    if (!state.token) {
      // The server may have no ADMIN_TOKEN configured; try without one.
      try {
        const response = await fetch(`${state.apiBase}/api/admin/system`);
        if (response.ok) {
          showApp();
          await loadOverview();
          return;
        }
      } catch { /* fall through to gate */ }
      showLogin();
      return;
    }

    const ok = await tryEnter();
    if (!ok) {
      $('#tokenInput').value = state.token;
      showLogin();
    }
  }

  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', init);
  } else {
    init();
  }
})();
