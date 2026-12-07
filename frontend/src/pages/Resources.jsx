import { useEffect, useMemo, useState } from 'react'
import { api } from '../api'

const MEDIUM_FILTERS = ['All Mediums', 'Tamil', 'English', 'Bilingual']
const STD_FILTERS = ['All Classes', '6th Std', '7th Std', '8th Std', '9th Std', '10th Std', '11th Std', '12th Std', 'Current Affairs', 'General']
const TYPE_FILTERS = ['All types', 'Samacheer PDF', 'Current Affairs', 'Study Doc', 'Master Pack Doc', 'Master Pack JSON']

function iconForResource(rtype) {
  if (rtype === 'Samacheer PDF') return '📕'
  if (rtype === 'Current Affairs') return '📰'
  if (rtype === 'Master Pack Doc' || rtype === 'Study Doc') return '📝'
  return '📦'
}

export default function Resources() {
  const [items, setItems] = useState([])
  const [loading, setLoading] = useState(true)
  const [medium, setMedium] = useState('All Mediums')
  const [stdLevel, setStdLevel] = useState('All Classes')
  const [subject, setSubject] = useState('All')
  const [type, setType] = useState('All types')
  const [search, setSearch] = useState('')
  const [onlySaved, setOnlySaved] = useState(false)

  useEffect(() => {
    api.getResources()
      .then((res) => setItems(res.items || []))
      .catch(() => setItems([]))
      .finally(() => setLoading(false))
  }, [])

  const subjects = useMemo(() => {
    const uniq = Array.from(new Set(items.map((r) => r.subject))).sort()
    return ['All', ...uniq]
  }, [items])

  const filtered = useMemo(() => {
    const q = search.trim().toLowerCase()
    return items.filter((r) => {
      if (onlySaved && !r.saved) return false
      if (medium !== 'All Mediums' && r.medium !== medium) return false
      if (stdLevel !== 'All Classes' && r.stdLevel !== stdLevel) return false
      if (subject !== 'All' && r.subject !== subject) return false
      if (type !== 'All types' && r.resourceType !== type) return false
      if (q && !r.title.toLowerCase().includes(q) && !r.subject.toLowerCase().includes(q) && !r.stdLevel.toLowerCase().includes(q)) {
        return false
      }
      return true
    })
  }, [items, medium, stdLevel, subject, type, search, onlySaved])

  const completedCount = items.filter((r) => r.completed).length
  const savedCount = items.filter((r) => r.saved).length
  const pct = items.length > 0 ? Math.round((completedCount / items.length) * 100) : 0

  const toggleStatus = async (item, patch) => {
    const nextCompleted = patch.completed !== undefined ? patch.completed : item.completed
    const nextSaved = patch.saved !== undefined ? patch.saved : item.saved
    setItems((prev) =>
      prev.map((x) => (x.id === item.id ? { ...x, completed: nextCompleted, saved: nextSaved } : x))
    )
    try {
      await api.updateResourceStatus(item.id, { completed: nextCompleted, saved: nextSaved })
    } catch {
      // revert on error
      setItems((prev) => prev.map((x) => (x.id === item.id ? item : x)))
    }
  }

  return (
    <div className="space-y-4">
      <div>
        <h1 className="text-2xl font-extrabold text-navy dark:text-white">Resources &amp; TNPSC Books</h1>
        <p className="text-sm text-gray-500 dark:text-slate-400">
          Samacheer Kalvi 6th–12th Tamil &amp; English Medium books, Current Affairs &amp; notes from Google Drive
        </p>
      </div>

      {/* Progress header */}
      <div className="bg-navy text-white rounded-2xl p-4 flex justify-between items-center flex-wrap gap-3">
        <div>
          <p className="text-sm">
            Completed <b>{completedCount}</b> of {items.length} resources
          </p>
          <div className="w-48 h-2 bg-white/20 rounded-full mt-2 overflow-hidden">
            <div className="h-full bg-accent rounded-full transition-all" style={{ width: `${pct}%` }} />
          </div>
        </div>
        <button
          type="button"
          onClick={() => setOnlySaved((v) => !v)}
          className={`text-sm rounded-full px-3.5 py-1.5 font-semibold transition ${
            onlySaved ? 'bg-accent text-navy' : 'bg-white/10 text-white'
          }`}
        >
          🔖 Saved: {savedCount}
        </button>
      </div>

      {/* Filters */}
      <div className="flex flex-wrap gap-2">
        <select
          aria-label="Filter by medium"
          value={medium}
          onChange={(e) => setMedium(e.target.value)}
          className="border dark:border-slate-700 rounded-lg px-3 py-2 text-sm bg-white dark:bg-slate-800 dark:text-white"
        >
          {MEDIUM_FILTERS.map((m) => <option key={m}>{m}</option>)}
        </select>
        <select
          aria-label="Filter by class"
          value={stdLevel}
          onChange={(e) => setStdLevel(e.target.value)}
          className="border dark:border-slate-700 rounded-lg px-3 py-2 text-sm bg-white dark:bg-slate-800 dark:text-white"
        >
          {STD_FILTERS.map((c) => <option key={c}>{c}</option>)}
        </select>
        <select
          aria-label="Filter by resource type"
          value={type}
          onChange={(e) => setType(e.target.value)}
          className="border dark:border-slate-700 rounded-lg px-3 py-2 text-sm bg-white dark:bg-slate-800 dark:text-white"
        >
          {TYPE_FILTERS.map((t) => <option key={t}>{t}</option>)}
        </select>
        <input
          value={search}
          onChange={(e) => setSearch(e.target.value)}
          placeholder="Search book, class or subject..."
          className="border dark:border-slate-700 rounded-lg px-3 py-2 text-sm flex-1 min-w-[180px] bg-white dark:bg-slate-800 dark:text-white focus:outline-none focus:ring-2 ring-navy/30"
        />
      </div>

      {/* Subject pills */}
      <div className="flex gap-2 overflow-x-auto pb-1">
        {subjects.map((s) => (
          <button
            key={s}
            type="button"
            onClick={() => setSubject(s)}
            className={`whitespace-nowrap border dark:border-slate-700 rounded-full px-4 py-1.5 text-sm font-medium ${
              subject === s
                ? 'bg-navy text-white border-navy'
                : 'bg-white dark:bg-slate-800 text-navy dark:text-slate-200 hover:bg-gray-50'
            }`}
          >
            {s}
          </button>
        ))}
      </div>

      {!loading && (
        <p className="text-xs text-gray-500 dark:text-slate-400">
          Showing <b>{filtered.length}</b> of {items.length} Google Drive books &amp; materials
        </p>
      )}

      {/* Cards */}
      {loading ? (
        <div className="bg-white dark:bg-slate-800 rounded-2xl p-6 text-center text-sm text-gray-500">
          Loading Google Drive books library...
        </div>
      ) : filtered.length === 0 ? (
        <div className="bg-white dark:bg-slate-800 rounded-2xl p-6 text-center text-sm text-gray-500">
          No books matched your filter. Try selecting &quot;All Mediums&quot; or &quot;All Classes&quot;.
        </div>
      ) : (
        <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-4">
          {filtered.map((r) => (
            <div key={r.id} className="bg-white dark:bg-slate-800 rounded-2xl p-5 shadow-sm flex flex-col">
              <div className="flex justify-between items-start gap-2 mb-3">
                <div className="w-11 h-11 rounded-xl bg-orange-100 flex items-center justify-center text-xl shrink-0">
                  {iconForResource(r.resourceType)}
                </div>
                <div className="flex flex-wrap justify-end gap-1">
                  <span className="text-[11px] bg-amber-100 text-amber-800 rounded-full px-2.5 py-0.5 font-semibold">
                    {r.stdLevel}
                  </span>
                  <span className="text-[11px] bg-gray-100 dark:bg-slate-700 text-gray-700 dark:text-slate-200 rounded-full px-2.5 py-0.5">
                    {r.medium}
                  </span>
                </div>
              </div>
              <p className="font-bold text-navy dark:text-white leading-snug">{r.title}</p>
              <p className="text-xs text-gray-500 dark:text-slate-400 mt-1 mb-4">
                {r.subject} · {r.resourceType} · {r.sizeLabel}
              </p>
              <div className="mt-auto flex items-center gap-2 pt-2 border-t dark:border-slate-700">
                <label className="flex items-center gap-1.5 text-xs text-gray-600 dark:text-slate-300 cursor-pointer">
                  <input
                    type="checkbox"
                    checked={!!r.completed}
                    onChange={() => toggleStatus(r, { completed: !r.completed })}
                  />
                  Done
                </label>
                <button
                  type="button"
                  onClick={() => toggleStatus(r, { saved: !r.saved })}
                  className={`text-xs px-2.5 py-1 rounded-lg border dark:border-slate-600 ${
                    r.saved ? 'bg-amber-100 border-amber-300 text-amber-800 font-semibold' : 'text-gray-500'
                  }`}
                >
                  {r.saved ? '🔖 Saved' : 'Save'}
                </button>
                <span className="flex-1" />
                <a
                  href={r.driveUrl}
                  target="_blank"
                  rel="noopener noreferrer"
                  className="bg-navy text-white rounded-xl px-3.5 py-2 text-xs font-semibold hover:bg-navydark"
                >
                  Open PDF ↗
                </a>
              </div>
            </div>
          ))}
        </div>
      )}
    </div>
  )
}
