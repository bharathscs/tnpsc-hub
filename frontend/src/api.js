function getCookie(name) {
  const prefix = `${name}=`;
  for (const part of document.cookie.split(';')) {
    const trimmed = part.trim();
    if (trimmed.startsWith(prefix)) {
      return decodeURIComponent(trimmed.slice(prefix.length));
    }
  }
  return '';
}

export async function apiFetch(path, opts = {}) {
  const method = String(opts.method || 'GET').toUpperCase();
  const headers = {
    'Content-Type': 'application/json',
    ...(opts.headers || {}),
  };
  if (method !== 'GET' && method !== 'HEAD') {
    const csrf = getCookie('tnpschub_csrf');
    if (csrf) headers['X-CSRF-Token'] = csrf;
  }

  const res = await fetch(path, {
    credentials: 'same-origin',
    ...opts,
    headers,
  });

  let data = {};
  try {
    data = await res.json();
  } catch {
    data = {};
  }

  if (!res.ok) {
    const err = new Error(data.error || `Request failed (${res.status})`);
    err.status = res.status;
    throw err;
  }
  return data;
}

export const api = {
  getAuthConfig: () => apiFetch('/api/auth/config'),
  requestOtp: (body) => apiFetch('/api/auth/register/request-otp', { method: 'POST', body: JSON.stringify(body) }),
  verifyOtp: (body) => apiFetch('/api/auth/register/verify-otp', { method: 'POST', body: JSON.stringify(body) }),
  login: (body) => apiFetch('/api/auth/login', { method: 'POST', body: JSON.stringify(body) }),
  logout: () => apiFetch('/api/auth/logout', { method: 'POST', body: '{}' }),
  getMe: () => apiFetch('/api/me'),
  updateProfile: (body) => apiFetch('/api/me/profile', { method: 'PUT', body: JSON.stringify(body) }),
  deleteAccount: () => apiFetch('/api/me', { method: 'DELETE' }),
  getDashboard: () => apiFetch('/api/dashboard'),
  getResources: () => apiFetch('/api/resources'),
  getResource: (id) => apiFetch(`/api/resources/${encodeURIComponent(id)}`),
  updateResourceStatus: (id, body) =>
    apiFetch(`/api/resources/${encodeURIComponent(id)}/status`, {
      method: 'PUT',
      body: JSON.stringify(body),
    }),
  getTests: () => apiFetch('/api/tests'),
  getTestById: (id) => apiFetch(`/api/tests/${encodeURIComponent(id)}`),
  submitTest: (body) => apiFetch('/api/tests/submit', { method: 'POST', body: JSON.stringify(body) }),
  getAttempt: (id) => apiFetch(`/api/tests/attempts/${encodeURIComponent(id)}`),
  getBatchQuestions: (params = {}) => {
    const sp = new URLSearchParams();
    if (params.subject && params.subject !== 'All') sp.set('subject', params.subject);
    if (params.q) sp.set('q', params.q);
    if (params.limit) sp.set('limit', String(params.limit));
    const qs = sp.toString();
    return apiFetch(`/api/batch-questions${qs ? `?${qs}` : ''}`);
  },
  getDaily: () => apiFetch('/api/daily'),
  answerDaily: (body) => apiFetch('/api/daily/answer', { method: 'POST', body: JSON.stringify(body) }),
  getProgress: () => apiFetch('/api/progress'),
};
