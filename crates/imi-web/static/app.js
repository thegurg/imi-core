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

async function loadProfiles() {
  try {
    const res = await API.get('/api/profiles');
    $('scan-profile').innerHTML = res.data
      .map((p) => `<option value="${escapeHtml(p.name)}">${escapeHtml(p.name)} (${escapeHtml(p.role)}, ${p.modules} modules)</option>`)
      .join('') || '<option value="">No profiles found</option>';
  } catch (e) {
    console.error(e);
  }
}

$('scan-form').addEventListener('submit', async (e) => {
  e.preventDefault();
  const profile = $('scan-profile').value;
  if (!profile) { alert('No profile selected'); return; }
  $('scan-output').textContent = `Starting scan with profile ${profile}…`;
  $('progress-bar').style.width = '0%';
  try {
    const res = await API.post('/api/scan', {
      profile,
      target: $('scan-target').value || null,
      flag_regex: $('scan-flag').value || null,
    });
    $('scan-output').textContent = `Scan job ${res.data} started.`;
    pollScan();
  } catch (err) {
    $('scan-output').textContent = `Error: ${err.message}`;
  }
});

let scanWs = null;
let wsCompleted = 0;
let wsTotal = 0;

function connectScanSocket() {
  if (scanWs && scanWs.readyState <= 1) return;
  const scheme = location.protocol === 'https:' ? 'wss:' : 'ws:';
  scanWs = new WebSocket(`${scheme}//${location.host}/ws/scan`);
  scanWs.onmessage = (event) => {
    let msg;
    try { msg = JSON.parse(event.data); } catch (e) { return; }
    if (msg.type === 'connected') {
      $('progress-text').textContent = 'Live progress connected.';
      return;
    }
    if (msg.type === 'scan_started') {
      wsCompleted = 0; wsTotal = msg.total_modules || 0;
      $('progress-bar').style.width = '0%';
    } else if (msg.type === 'module_started') {
      wsTotal = msg.total || wsTotal;
      $('progress-text').textContent = `Running ${msg.module_id} (${msg.index + 1}/${wsTotal})`;
    } else if (msg.type === 'module_finished') {
      wsCompleted += 1;
      const pct = wsTotal ? Math.round((wsCompleted / wsTotal) * 100) : 0;
      $('progress-bar').style.width = `${Math.min(pct, 100)}%`;
      $('progress-text').textContent = `Completed ${msg.module_id}: ${msg.findings} findings (${wsCompleted}/${wsTotal})`;
    } else if (msg.type === 'scan_finished') {
      $('progress-bar').style.width = '100%';
      $('progress-text').textContent = `Finished: ${msg.findings_total} findings, ${msg.errors} errors`;
      loadReports(); loadStats();
    }
  };
  scanWs.onclose = () => { scanWs = null; };
}

async function pollScan() {
  connectScanSocket();
  try {
    const res = await API.get('/api/scan/status');
    const job = res.data;
    if (!job) return;
    const pct = job.total ? Math.round((job.completed / job.total) * 100) : 0;
    $('progress-bar').style.width = `${Math.min(pct, 100)}%`;
    $('progress-text').textContent = job.running
      ? `Running ${job.profile}: ${job.current_module || 'initializing'} (${job.completed}/${job.total})`
      : (job.finished_at_ms ? `Finished: ${job.findings} findings${job.error ? ' · ' + job.error : ''}` : 'No scan running.');
    $('scan-output').textContent = JSON.stringify(job, null, 2);
    if (job.running) {
      setTimeout(pollScan, 500);
    } else {
      loadReports();
      loadStats();
    }
  } catch (e) {
    console.error(e);
  }
}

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
loadReports();
setInterval(loadHealth, 10000);
