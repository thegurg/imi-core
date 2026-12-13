// imi-core web UI — API client and rendering.

const API = {
  async get(path) {
    const r = await fetch(path);
    if (!r.ok) throw new Error(`${r.status} ${r.statusText}`);
    return r.json();
  },
  async post(path, body) {
    const r = await fetch(path, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: body === undefined ? undefined : JSON.stringify(body),
    });
    if (!r.ok) throw new Error(`${r.status} ${r.statusText}`);
    return r.json();
  },
};

const $ = (id) => document.getElementById(id);

function escapeHtml(s) {
  return String(s ?? '').replace(/[&<>"']/g, (c) => ({
    '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;',
  }[c]));
}

function severityClass(sev) {
  return `sev sev-${String(sev || 'info').toLowerCase()}`;
}

// --- Tabs ---

document.querySelectorAll('.tab').forEach((btn) => {
  btn.addEventListener('click', () => {
    document.querySelectorAll('.tab').forEach((b) => b.classList.remove('active'));
    document.querySelectorAll('.panel').forEach((p) => p.classList.remove('active'));
    btn.classList.add('active');
    $(btn.dataset.tab).classList.add('active');
  });
});

// --- Health and stats ---

async function loadHealth() {
  try {
    const res = await API.get('/api/health');
    $('health').textContent = res.ok ? '● online' : '● degraded';
    $('health').className = 'health ok';
  } catch (e) {
    $('health').textContent = '● offline';
    $('health').className = 'health bad';
  }
}

async function loadStats() {
  try {
    const [mods, profiles, reports, status] = await Promise.all([
      API.get('/api/modules'),
      API.get('/api/profiles'),
      API.get('/api/reports'),
      API.get('/api/scan/status'),
    ]);
    $('stat-modules').textContent = mods.data.length;
    $('stat-profiles').textContent = profiles.data.length;
    $('stat-reports').textContent = reports.data.length;
    const job = status.data;
    $('stat-scan').textContent = job ? (job.running ? `running: ${job.completed}/${job.total}` : 'idle') : 'idle';

    const packs = {};
    mods.data.forEach((m) => { packs[m.category || m.module_type] = (packs[m.category || m.module_type] || 0) + 1; });
    $('packs').innerHTML = Object.entries(packs)
      .map(([k, v]) => `<span class="chip">${escapeHtml(k)} <b>${v}</b></span>`)
      .join('') || '<span class="muted">No modules</span>';
  } catch (e) {
    console.error(e);
  }
}

// --- Modules ---

async function loadModules() {
  try {
    const res = await API.get('/api/modules');
    const rows = res.data.map((m) => `
      <tr>
        <td><code>${escapeHtml(m.id)}</code></td>
        <td>${escapeHtml(m.module_type)}</td>
        <td>${escapeHtml(m.language)}</td>
        <td>v${escapeHtml(m.version)}</td>
        <td>${escapeHtml(m.description)}</td>
        <td><button class="btn small" data-doctor="${escapeHtml(m.id)}">Doctor</button></td>
      </tr>`).join('');
    $('modules-body').innerHTML = rows || '<tr><td colspan="6">No modules found</td></tr>';
    document.querySelectorAll('[data-doctor]').forEach((btn) => {
      btn.addEventListener('click', () => runDoctor(btn.dataset.doctor));
    });
  } catch (e) {
    $('modules-body').innerHTML = `<tr><td colspan="6">Error: ${escapeHtml(e.message)}</td></tr>`;
  }
}

async function runDoctor(id) {
  $('doctor-output').textContent = `Running doctor for ${id}…`;
  try {
    const res = await API.post(`/api/doctor/${encodeURIComponent(id)}`);
    $('doctor-output').textContent = res.data;
  } catch (e) {
    $('doctor-output').textContent = `Error: ${e.message}`;
  }
}

$('refresh-modules').addEventListener('click', loadModules);

// --- Store ---

async function loadStorePaths() {
  try {
    const res = await API.get('/api/paths');
    const p = res.data;
    $('store-paths').textContent = `modules: ${p.modules} · profiles: ${p.profiles} · registry: ${p.registry}`;
  } catch (e) {
    $('store-paths').textContent = `Paths unavailable: ${e.message}`;
  }
}

async function loadStore() {
  try {
    await loadStorePaths();
    const res = await API.get('/api/store');
    if (res.ok === false) {
      $('store-body').innerHTML = `<tr><td colspan="7">${escapeHtml(res.error)}</td></tr>`;
      return;
    }
    const rows = res.data.map((m) => `
      <tr>
        <td><code>${escapeHtml(m.id)}</code></td>
        <td>${escapeHtml(m.category)}</td>
        <td>${escapeHtml(m.module_type)}</td>
        <td>v${escapeHtml(m.version)}</td>
        <td>${escapeHtml(m.language)}</td>
        <td>${escapeHtml(m.description)}</td>
        <td><button class="btn small" data-store-action="${m.installed ? 'remove' : 'install'}" data-store-id="${escapeHtml(m.id)}">${m.installed ? 'Remove' : 'Install'}</button></td>
      </tr>`).join('');
    $('store-body').innerHTML = rows || '<tr><td colspan="7">Registry is empty</td></tr>';
    document.querySelectorAll('[data-store-action]').forEach((btn) => {
      btn.addEventListener('click', () => storeAction(btn.dataset.storeAction, btn.dataset.storeId));
    });
  } catch (e) {
    $('store-body').innerHTML = `<tr><td colspan="7">Error: ${escapeHtml(e.message)}</td></tr>`;
  }
}

async function storeAction(action, id) {
  $('store-output').textContent = `${action} ${id}…`;
  try {
    const res = await API.post(`/api/store/${action}`, { id });
    $('store-output').textContent = JSON.stringify(res, null, 2);
    await loadStore();
    loadStats();
    loadModules();
  } catch (e) {
    $('store-output').textContent = `Error: ${e.message}`;
  }
}

$('refresh-store').addEventListener('click', loadStore);

// --- Scan ---

let selectedProfile = null;
let currentReportId = null;
let scanWs = null;
let wsCompleted = 0;
let wsTotal = 0;
let scanPollTimer = null;

async function loadProfiles() {
  try {
    const res = await API.get('/api/profiles');
    const profiles = res.data;
    if (!profiles.length) {
      $('profile-cards').innerHTML = '<p class="muted">No profiles found. Add a .toml file to the profiles directory.</p>';
      return;
    }
    $('profile-cards').innerHTML = profiles.map((p) => `
      <button class="profile-card" data-profile="${escapeHtml(p.name)}">
        <div class="profile-card-title">${escapeHtml(p.name)}</div>
        <div class="profile-card-role">${escapeHtml(p.role || 'general')}</div>
        <div class="profile-card-desc">${escapeHtml(p.description)}</div>
        <div class="profile-card-meta">${p.modules} module(s) · ${p.path}</div>
      </button>`).join('');
    document.querySelectorAll('[data-profile]').forEach((card) => {
      card.addEventListener('click', () => selectProfile(profiles.find((p) => p.name === card.dataset.profile)));
    });
  } catch (e) {
    $('profile-cards').innerHTML = `<p class="muted">Error loading profiles: ${escapeHtml(e.message)}</p>`;
  }
}

function selectProfile(profile) {
  selectedProfile = profile;
  document.querySelectorAll('[data-profile]').forEach((c) => {
    c.classList.toggle('selected', c.dataset.profile === profile.name);
  });
  renderPreview();
  $('scan-start').disabled = false;
  $('scan-phase').textContent = 'Ready';
}

function renderPreview() {
  if (!selectedProfile) {
    $('preview-modules').innerHTML = '<span class="muted">Select a profile above.</span>';
    return;
  }
  const list = selectedProfile.module_list || [];
  $('preview-modules').innerHTML = list.length
    ? list.map((m) => `<span class="chip module-chip ${m.enabled ? '' : 'disabled'}">${escapeHtml(m.id)}${m.enabled ? '' : ' (off)'}</span>`).join('')
    : '<span class="muted">No module overrides — all discovered modules will run.</span>';
}

document.querySelectorAll('.sample-target').forEach((chip) => {
  chip.addEventListener('click', () => { $('scan-target').value = chip.dataset.value; });
});

function appendEvent(text, cls = '') {
  const line = document.createElement('div');
  if (cls) line.className = cls;
  line.textContent = text;
  $('event-log').appendChild(line);
  $('event-log').scrollTop = $('event-log').scrollHeight;
}

function resetScanUI() {
  currentReportId = null;
  $('preview-modules').style.display = '';
  $('scan-progress-block').style.display = 'block';
  $('scan-result-block').style.display = 'none';
  $('preview-modules').style.display = 'none';
  $('event-log').innerHTML = '';
  $('progress-bar').style.width = '0%';
  $('progress-percent').textContent = '0%';
  $('progress-text').textContent = 'Preparing scan…';
  $('scan-output').textContent = '';
  $('scan-start').disabled = true;
  $('scan-cancel').disabled = false;
  $('scan-phase').textContent = 'Running';
}

function connectScanSocket() {
  if (scanWs && scanWs.readyState <= 1) return;
  const scheme = location.protocol === 'https:' ? 'wss:' : 'ws:';
  scanWs = new WebSocket(`${scheme}//${location.host}/ws/scan`);
  scanWs.onmessage = (event) => {
    let msg;
    try { msg = JSON.parse(event.data); } catch (e) { return; }
    if (msg.type === 'connected') return;
    if (msg.type === 'scan_started') {
      wsCompleted = 0; wsTotal = msg.total_modules || 0;
      appendEvent(`Scan started: ${msg.profile} (${wsTotal} modules)`);
      $('progress-bar').style.width = '0%';
      $('progress-percent').textContent = '0%';
    } else if (msg.type === 'module_started') {
      wsTotal = msg.total || wsTotal;
      $('progress-text').textContent = `Running ${msg.module_id} (${msg.index + 1}/${wsTotal})`;
      appendEvent(`→ ${msg.module_id}`);
    } else if (msg.type === 'module_finished') {
      wsCompleted += 1;
      const pct = wsTotal ? Math.round((wsCompleted / wsTotal) * 100) : 0;
      $('progress-bar').style.width = `${Math.min(pct, 100)}%`;
      $('progress-percent').textContent = `${pct}%`;
      const cls = msg.errors ? 'ev-error' : (msg.findings ? 'ev-find' : '');
      appendEvent(`✓ ${msg.module_id}: ${msg.findings} finding(s)${msg.errors ? `, ${msg.errors} error(s)` : ''} (${wsCompleted}/${wsTotal})`, cls);
    } else if (msg.type === 'scan_finished') {
      appendEvent(`Finished: ${msg.findings_total} finding(s), ${msg.errors} error(s)`);
      $('progress-bar').style.width = '100%';
      $('progress-percent').textContent = '100%';
      $('progress-text').textContent = 'Scan finished.';
      $('scan-cancel').disabled = true;
      $('scan-phase').textContent = 'Complete';
      fetchJobForReport();
    }
  };
  scanWs.onclose = () => { scanWs = null; };
}

async function fetchJobForReport() {
  try {
    const res = await API.get('/api/scan/status');
    const job = res.data;
    $('scan-output').textContent = JSON.stringify(job, null, 2);
    if (job && job.report_id) await finishScan(job.report_id, job);
  } catch (e) {
    $('progress-text').textContent = `Could not load result: ${e.message}`;
  }
}

async function finishScan(reportId, job) {
  if (currentReportId === reportId) return;
  currentReportId = reportId;
  try {
    const report = await (await fetch(`/api/reports/${encodeURIComponent(reportId)}`)).json();
    const bySev = report.summary.findings_by_severity || {};
    $('result-summary').innerHTML = Object.entries(bySev)
      .map(([sev, count]) => `<div class="card"><div class="card-label">${escapeHtml(sev)}</div><div class="card-value">${count}</div></div>`)
      .join('') + `<div class="card"><div class="card-label">Errors</div><div class="card-value">${report.summary.error}</div></div>`;

    const all = [];
    report.modules.forEach((m) => m.findings.forEach((f) => all.push({ ...f, module: m.module_id })));
    $('result-findings').innerHTML = all.length
      ? `<h3>Top findings</h3>` + all.slice(0, 8).map((f) => `
          <div class="result-finding">
            <span class="sev sev-${escapeHtml(String(f.severity).toLowerCase())}">${escapeHtml(f.severity)}</span>
            <span class="rf-id">${escapeHtml(f.module)}:${escapeHtml(f.id)}</span>
            <span>${escapeHtml(f.title)}</span>
          </div>`).join('')
      : '<p class="muted">No findings.</p>';
    if (job && job.error) appendEvent(job.error, 'ev-error');
    $('scan-result-block').style.display = 'block';
  } catch (e) {
    $('progress-text').textContent = `Could not load report: ${e.message}`;
  }
}

async function startScan() {
  if (!selectedProfile) { alert('Please select a profile first.'); return; }
  resetScanUI();
  try {
    const res = await API.post('/api/scan', {
      profile: selectedProfile.name,
      target: $('scan-target').value || null,
      flag_regex: $('scan-flag').value || null,
    });
    connectScanSocket();
    $('progress-text').textContent = `Job ${res.data} queued…`;
    appendEvent(`Submitted job ${res.data}`);
    if (scanPollTimer) clearInterval(scanPollTimer);
    scanPollTimer = setInterval(async () => {
      try {
        const status = await API.get('/api/scan/status');
        const job = status.data;
        if (job && !job.running && job.finished_at_ms) {
          clearInterval(scanPollTimer); scanPollTimer = null;
          if (job.report_id && !currentReportId) await finishScan(job.report_id, job);
        }
      } catch (e) { /* ignore transient poll errors */ }
    }, 1000);
  } catch (err) {
    $('progress-text').textContent = `Error: ${err.message}`;
    appendEvent(`Error: ${err.message}`, 'ev-error');
    $('scan-start').disabled = false;
    $('scan-cancel').disabled = true;
  }
}

$('scan-start').addEventListener('click', startScan);
$('scan-cancel').addEventListener('click', async () => {
  try {
    await API.post('/api/scan/cancel');
    appendEvent('Stop requested…', 'ev-error');
    $('scan-cancel').disabled = true;
  } catch (e) {
    appendEvent(`Stop failed: ${e.message}`, 'ev-error');
  }
});

function openReport(id) {
  document.querySelector('[data-tab="reports"]').click();
  loadReport(id);
}
$('open-report').addEventListener('click', () => {
  if (currentReportId) openReport(currentReportId);
});

// --- Reports ---

async function loadReports() {
  try {
    const res = await API.get('/api/reports');
    $('report-list').innerHTML = res.data.length
      ? res.data.map((id) => `<li data-report="${escapeHtml(id)}">${escapeHtml(id)}</li>`).join('')
      : '<li>No reports yet — run a scan first.</li>';
    $('stat-reports').textContent = res.data.length;
    document.querySelectorAll('[data-report]').forEach((li) => {
      li.addEventListener('click', () => loadReport(li.dataset.report));
    });
  } catch (e) {
    $('report-list').innerHTML = `<li>Error: ${escapeHtml(e.message)}</li>`;
  }
}

async function loadReport(id) {
  try {
    const r = await fetch(`/api/reports/${encodeURIComponent(id)}`);
    const report = await r.json();
    $('report-summary').innerHTML = `
      <b>${escapeHtml(report.profile)}</b> · ${escapeHtml(report.target_role)} ·
      ${report.summary.findings_total} findings ·
      ${report.summary.error} error(s) ·
      ${escapeHtml(report.scan_id)}`;
    const rows = [];
    report.modules.forEach((m) => {
      m.findings.forEach((f) => {
        const evidence = f.evidence
          ? `${f.evidence.path || ''} ${f.evidence.observed || ''}`.trim()
          : '';
        rows.push(`
          <tr>
            <td><span class="${severityClass(f.severity)}">${escapeHtml(f.severity)}</span></td>
            <td><code>${escapeHtml(f.id)}</code></td>
            <td>${escapeHtml(m.module_id)}</td>
            <td>${escapeHtml(f.title)}</td>
            <td class="evidence">${escapeHtml(evidence)}</td>
          </tr>`);
      });
    });
    $('findings-body').innerHTML = rows.join('') || '<tr><td colspan="5">No findings in this report.</td></tr>';
    document.querySelectorAll('[data-report]').forEach((li) => li.classList.toggle('selected', li.dataset.report === id));
  } catch (e) {
    $('report-summary').textContent = `Error: ${e.message}`;
  }
}

$('refresh-reports').addEventListener('click', loadReports);

// --- Init ---

loadHealth();
loadStats();
loadModules();
loadStore();
loadProfiles();
renderPreview();
loadReports();
setInterval(loadHealth, 10000);
