import { useState } from 'react'
import { api } from '../api'

const EXAM_OPTS = ['Group 1', 'Group 2', 'Group 2A', 'Group 4', 'VAO']
const LEVEL_OPTS = ['Beginner', 'Intermediate', 'Advanced']
const TIME_OPTS = ['30 min', '1 hr', '2 hrs', '3 hrs']
const LANG_OPTS = ['Tamil', 'English', 'Tanglish']

export default function Profile({ user, onUserChange, onLogout }) {
  const [name, setName] = useState(user?.name || '')
  const [exam, setExam] = useState(user?.exam || 'Group 4')
  const [level, setLevel] = useState(user?.level || 'Intermediate')
  const [time, setTime] = useState(TIME_OPTS.includes(user?.dailyTime) ? user.dailyTime : '1 hr')
  const [language, setLanguage] = useState(user?.language || 'Tamil')
  const [theme, setTheme] = useState(user?.theme === 'dark' ? 'dark' : 'light')
  const [notifyDaily, setNotifyDaily] = useState(user?.notifyDaily ?? true)
  const [notifyTest, setNotifyTest] = useState(user?.notifyTest ?? true)
  const [notifyAnnouncements, setNotifyAnnouncements] = useState(user?.notifyAnnouncements ?? true)
  const [saved, setSaved] = useState(false)
  const [saving, setSaving] = useState(false)
  const [error, setError] = useState('')
  const [confirmOpen, setConfirmOpen] = useState(false)
  const [deleteText, setDeleteText] = useState('')

  const save = async (overrideTheme) => {
    setError('')
    setSaving(true)
    const nextTheme = typeof overrideTheme === 'string' ? overrideTheme : theme
    try {
      const res = await api.updateProfile({
        name: name.trim() || user?.name || 'Aspirant',
        exam,
        level,
        dailyTime: time,
        language,
        theme: nextTheme,
        notifyDaily,
        notifyTest,
        notifyAnnouncements,
      })
      onUserChange(res.user)
      setSaved(true)
      setTimeout(() => setSaved(false), 2000)
    } catch (err) {
      setError(err.message)
    } finally {
      setSaving(false)
    }
  }

  const switchTheme = (next) => {
    setTheme(next)
    save(next)
  }

  const handleDelete = async () => {
    if (deleteText.trim().toUpperCase() !== 'DELETE') {
      return setError('Type DELETE to permanently delete your account')
    }
    try {
      await api.deleteAccount()
      onLogout()
    } catch (err) {
      setError(err.message)
    }
  }

  return (
    <div className="space-y-5 max-w-xl mx-auto">
      <h1 className="text-2xl font-extrabold text-navy dark:text-white">Profile &amp; Settings</h1>

      <div className="flex items-center gap-4 bg-white dark:bg-slate-800 rounded-2xl p-5 shadow-sm">
        <div className="w-16 h-16 rounded-full bg-navy text-accent text-2xl font-bold flex items-center justify-center shrink-0">
          {(name?.[0] || 'T').toUpperCase()}
        </div>
        <div>
          <p className="font-bold text-navy dark:text-white text-lg">{name}</p>
          <p className="text-sm text-gray-500 dark:text-slate-400">
            {exam} · {level} · {user?.email}
          </p>
        </div>
      </div>

      {error && (
        <div role="alert" className="bg-red-50 border border-red-200 text-red-700 rounded-xl px-4 py-2.5 text-sm">
          {error}
        </div>
      )}

      <section className="bg-white dark:bg-slate-800 rounded-2xl p-5 shadow-sm space-y-4">
        <div>
          <label htmlFor="profName" className="block text-sm font-semibold mb-1">Name</label>
          <input
            id="profName"
            value={name}
            onChange={(e) => setName(e.target.value)}
            className="w-full border dark:border-slate-600 rounded-xl px-4 py-2.5 bg-white dark:bg-slate-900 focus:outline-none focus:ring-2 ring-navy/30"
          />
        </div>
        <div>
          <label className="block text-sm font-semibold mb-1">Verified Email</label>
          <input
            value={user?.email || ''}
            readOnly
            className="w-full border dark:border-slate-700 rounded-xl px-4 py-2.5 bg-gray-50 dark:bg-slate-900/60 text-gray-500"
          />
        </div>
        <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
          <div>
            <label htmlFor="profExam" className="block text-sm font-semibold mb-1">Target exam</label>
            <select
              id="profExam"
              value={exam}
              onChange={(e) => setExam(e.target.value)}
              className="w-full border dark:border-slate-600 rounded-xl px-4 py-2.5 bg-white dark:bg-slate-900"
            >
              {EXAM_OPTS.map((e) => <option key={e}>{e}</option>)}
            </select>
          </div>
          <div>
            <label htmlFor="profLevel" className="block text-sm font-semibold mb-1">Preparation level</label>
            <select
              id="profLevel"
              value={level}
              onChange={(e) => setLevel(e.target.value)}
              className="w-full border dark:border-slate-600 rounded-xl px-4 py-2.5 bg-white dark:bg-slate-900"
            >
              {LEVEL_OPTS.map((l) => <option key={l}>{l}</option>)}
            </select>
          </div>
        </div>
        <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
          <div>
            <label htmlFor="profTime" className="block text-sm font-semibold mb-1">Daily study time</label>
            <select
              id="profTime"
              value={time}
              onChange={(e) => setTime(e.target.value)}
              className="w-full border dark:border-slate-600 rounded-xl px-4 py-2.5 bg-white dark:bg-slate-900"
            >
              {TIME_OPTS.map((t) => <option key={t}>{t}</option>)}
            </select>
          </div>
          <div>
            <label htmlFor="profLang" className="block text-sm font-semibold mb-1">Language</label>
            <select
              id="profLang"
              value={language}
              onChange={(e) => setLanguage(e.target.value)}
              className="w-full border dark:border-slate-600 rounded-xl px-4 py-2.5 bg-white dark:bg-slate-900"
            >
              {LANG_OPTS.map((lg) => <option key={lg}>{lg}</option>)}
            </select>
          </div>
        </div>
        <button
          type="button"
          disabled={saving}
          onClick={() => save()}
          className="w-full bg-navy text-white rounded-xl py-3 font-semibold hover:bg-navydark disabled:opacity-50"
        >
          {saving ? 'Saving...' : saved ? 'Saved ✓' : 'Save changes'}
        </button>
      </section>

      <section className="bg-white dark:bg-slate-800 rounded-2xl p-5 shadow-sm space-y-3">
        <p className="font-bold text-navy dark:text-white">Appearance</p>
        <div className="flex gap-2">
          {[
            { id: 'light', label: 'Light' },
            { id: 'dark', label: 'Dark' },
          ].map((m) => (
            <button
              key={m.id}
              type="button"
              onClick={() => switchTheme(m.id)}
              className={`flex-1 border dark:border-slate-600 rounded-xl py-2.5 text-sm font-semibold ${
                theme === m.id ? 'bg-navy text-white border-navy' : ''
              }`}
            >
              {m.label}
            </button>
          ))}
        </div>

        <p className="font-bold text-navy dark:text-white pt-2">Notifications</p>
        {[
          { label: 'Daily question reminder', checked: notifyDaily, toggle: () => setNotifyDaily((v) => !v) },
          { label: 'Test reminders', checked: notifyTest, toggle: () => setNotifyTest((v) => !v) },
          { label: 'Announcements', checked: notifyAnnouncements, toggle: () => setNotifyAnnouncements((v) => !v) },
        ].map((n) => (
          <label key={n.label} className="flex items-center justify-between text-sm text-gray-600 dark:text-slate-300 py-1 cursor-pointer">
            {n.label}
            <input type="checkbox" checked={n.checked} onChange={n.toggle} className="w-4 h-4 accent-[#16233f]" />
          </label>
        ))}
      </section>

      <section className="bg-red-50 dark:bg-red-950/30 border border-red-200 dark:border-red-900 rounded-2xl p-5 space-y-3">
        <p className="font-bold text-red-600">Danger zone</p>
        <button
          type="button"
          onClick={onLogout}
          className="w-full border border-red-300 text-red-600 rounded-xl py-2.5 font-semibold"
        >
          Log out
        </button>

        {!confirmOpen ? (
          <button
            type="button"
            onClick={() => setConfirmOpen(true)}
            className="w-full bg-red-500 text-white rounded-xl py-2.5 font-semibold"
          >
            Delete account
          </button>
        ) : (
          <div className="bg-white dark:bg-slate-900 rounded-xl p-4 space-y-3 border border-red-200">
            <p className="text-xs text-red-600 font-semibold">
              This permanently removes your account, tests, and progress from PostgreSQL. Type DELETE to confirm:
            </p>
            <input
              value={deleteText}
              onChange={(e) => setDeleteText(e.target.value)}
              placeholder="Type DELETE"
              className="w-full border rounded-lg px-3 py-2 text-sm"
            />
            <div className="flex gap-2">
              <button
                type="button"
                onClick={handleDelete}
                className="flex-1 bg-red-600 text-white rounded-lg py-2 text-xs font-bold"
              >
                Confirm Delete
              </button>
              <button
                type="button"
                onClick={() => { setConfirmOpen(false); setDeleteText('') }}
                className="flex-1 border rounded-lg py-2 text-xs font-semibold"
              >
                Cancel
              </button>
            </div>
          </div>
        )}
      </section>
    </div>
  )
}
