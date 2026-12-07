import { useEffect, useMemo, useState } from 'react'
import { useSearchParams } from 'react-router-dom'
import { api } from '../api'

const CLASS_FOLDERS = [
  { key: '6th Std', label: '6th Book', sub: 'Term 1, 2 & 3 Samacheer PDFs + Master Pack', icon: '📘' },
  { key: '7th Std', label: '7th Book', sub: 'Term 1, 2 & 3 Samacheer PDFs', icon: '📗' },
  { key: '8th Std', label: '8th Book', sub: 'Samacheer Full Book PDFs', icon: '📙' },
  { key: '9th Std', label: '9th Book', sub: 'Samacheer Full Book PDFs', icon: '📕' },
  { key: '10th Std', label: '10th Book', sub: 'Board & TNPSC High-Priority PDFs + Docs', icon: '📒' },
  { key: '11th Std', label: '11th Book', sub: 'History, Polity, Economics, Geography, Tamil', icon: '📓' },
  { key: '12th Std', label: '12th Book', sub: 'History, Polity, Economics, Geography, Ethics', icon: '📔' },
  { key: 'Current Affairs', label: 'Current Affairs', sub: 'Daily & Monthly Current Affairs Notes', icon: '📰' },
]

function iconForResource(rtype) {
  if (rtype === 'Samacheer PDF') return '📕'
  if (rtype === 'Current Affairs') return '📰'
  if (rtype === 'Master Pack Doc' || rtype === 'Study Doc') return '📝'
  return '📦'
}

function ResourceCard({ item, onToggle }) {
  return (
    <div className="bg-white dark:bg-slate-800 rounded-2xl p-4 shadow-sm flex flex-col border border-gray-100 dark:border-slate-700">
      <div className="flex justify-between items-start gap-2 mb-2.5">
        <div className="w-10 h-10 rounded-xl bg-orange-100 flex items-center justify-center text-lg shrink-0">
          {iconForResource(item.resourceType)}
        </div>
        <div className="flex flex-wrap justify-end gap-1">
          <span className="text-[11px] bg-amber-100 text-amber-800 rounded-full px-2.5 py-0.5 font-semibold">
            {item.subject}
          </span>
          <span className="text-[11px] bg-gray-100 dark:bg-slate-700 text-gray-700 dark:text-slate-200 rounded-full px-2.5 py-0.5">
            {item.sizeLabel}
          </span>
        </div>
      </div>

      <p className="font-bold text-navy dark:text-white leading-snug text-sm mb-1">{item.title}</p>
      <p className="text-xs text-gray-500 dark:text-slate-400 mb-3">
        {item.stdLevel} · {item.resourceType}
      </p>

      <div className="mt-auto flex items-center gap-2 pt-2.5 border-t dark:border-slate-700">
        <label className="flex items-center gap-1.5 text-xs text-gray-600 dark:text-slate-300 cursor-pointer">
          <input
            type="checkbox"
            checked={!!item.completed}
            onChange={() => onToggle(item, { completed: !item.completed })}
          />
          Done
        </label>
        <button
          type="button"
          onClick={() => onToggle(item, { saved: !item.saved })}
          className={`text-xs px-2.5 py-1 rounded-lg border dark:border-slate-600 ${
            item.saved ? 'bg-amber-100 border-amber-300 text-amber-800 font-semibold' : 'text-gray-500'
          }`}
        >
          {item.saved ? '🔖 Saved' : 'Save'}
        </button>
        <span className="flex-1" />
        <a
          href={item.driveUrl}
          target="_blank"
          rel="noopener noreferrer"
          className="bg-navy text-white rounded-xl px-3.5 py-2 text-xs font-semibold hover:bg-navydark whitespace-nowrap"
        >
          Open PDF ↗
        </a>
      </div>
    </div>
  )
}

export default function Resources() {
  const [searchParams, setSearchParams] = useSearchParams()
  const selectedClass = searchParams.get('class') || ''

  const [items, setItems] = useState([])
  const [loading, setLoading] = useState(true)
  const [mediumTab, setMediumTab] = useState('both') // both | tamil | english
  const [search, setSearch] = useState('')
  const [onlySaved, setOnlySaved] = useState(false)

  useEffect(() => {
    api.getResources()
      .then((res) => setItems(res.items || []))
      .catch(() => setItems([]))
      .finally(() => setLoading(false))
  }, [])

  useEffect(() => {
    setMediumTab('both')
    setSearch('')
  }, [selectedClass])

  const openClassFolder = (clsKey) => {
    setOnlySaved(false)
    setSearchParams({ class: clsKey })
    window.scrollTo({ top: 0 })
  }

  const closeClassFolder = () => {
    setSearchParams({})
    setSearch('')
    window.scrollTo({ top: 0 })
  }

  const toggleStatus = async (item, patch) => {
    const nextCompleted = patch.completed !== undefined ? patch.completed : item.completed
    const nextSaved = patch.saved !== undefined ? patch.saved : item.saved
    setItems((prev) =>
      prev.map((x) => (x.id === item.id ? { ...x, completed: nextCompleted, saved: nextSaved } : x))
    )
    try {
      await api.updateResourceStatus(item.id, { completed: nextCompleted, saved: nextSaved })
    } catch {
      setItems((prev) => prev.map((x) => (x.id === item.id ? item : x)))
    }
  }

  const completedCount = items.filter((r) => r.completed).length
  const savedCount = items.filter((r) => r.saved).length
  const pct = items.length > 0 ? Math.round((completedCount / items.length) * 100) : 0

  const folderCards = useMemo(() => {
    return CLASS_FOLDERS.map((f) => {
      const list = items.filter((x) => x.stdLevel === f.key)
      const tamilPdfCount = list.filter((x) => x.medium === 'Tamil' && x.resourceType === 'Samacheer PDF').length
      const engPdfCount = list.filter((x) => x.medium === 'English' && x.resourceType === 'Samacheer PDF').length
      const doneCount = list.filter((x) => x.completed).length
      return {
        ...f,
        total: list.length,
        tamilPdfCount,
        engPdfCount,
        doneCount,
      }
    }).filter((f) => f.total > 0)
  }, [items])

  const classMeta = CLASS_FOLDERS.find((f) => f.key === selectedClass)

  const classGrouped = useMemo(() => {
    const q = search.trim().toLowerCase()
    const base = items.filter((r) => {
      if (selectedClass && r.stdLevel !== selectedClass) return false
      if (onlySaved && !r.saved) return false
      if (q && !r.title.toLowerCase().includes(q) && !r.subject.toLowerCase().includes(q) && !r.stdLevel.toLowerCase().includes(q)) {
        return false
      }
      return true
    })

    const isTextbookOrDoc = (r) => r.resourceType === 'Samacheer PDF' || r.resourceType === 'Study Doc'
    const tamilBooks = base.filter((r) => r.medium === 'Tamil' && isTextbookOrDoc(r))
    const englishBooks = base.filter((r) => r.medium === 'English' && isTextbookOrDoc(r))
    const extraNotes = base.filter(
      (r) => !isTextbookOrDoc(r) || (r.medium !== 'Tamil' && r.medium !== 'English')
    )

    return { all: base, tamilBooks, englishBooks, extraNotes }
  }, [items, selectedClass, onlySaved, search])

  const showSearchResults = !selectedClass && (search.trim().length > 0 || onlySaved)

  return (
    <div className="space-y-4">
      <div>
        <h1 className="text-2xl font-extrabold text-navy dark:text-white">
          {classMeta ? classMeta.label : 'Resources & TNPSC Books'}
        </h1>
        <p className="text-sm text-gray-500 dark:text-slate-400">
          {classMeta
            ? 'Tamil Medium & English Medium Samacheer textbooks from Google Drive'
            : 'Choose your class folder (6th Book – 12th Book) to view Tamil & English Medium PDFs'}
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

      {loading ? (
        <div className="bg-white dark:bg-slate-800 rounded-2xl p-6 text-center text-sm text-gray-500">
          Loading Google Drive books library...
        </div>
      ) : selectedClass ? (
        /* ---------- INSIDE CLASS FOLDER VIEW ---------- */
        <div className="space-y-5">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <button
              type="button"
              onClick={closeClassFolder}
              className="bg-white dark:bg-slate-800 border dark:border-slate-700 rounded-xl px-4 py-2 text-sm font-semibold text-navy dark:text-white hover:bg-gray-50"
            >
              ← All Books
            </button>

            <input
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              placeholder={`Search inside ${classMeta?.label || selectedClass}...`}
              className="border dark:border-slate-700 rounded-xl px-3.5 py-2 text-sm flex-1 min-w-[180px] bg-white dark:bg-slate-800 dark:text-white focus:outline-none focus:ring-2 ring-navy/30"
            />
          </div>

          {selectedClass !== 'Current Affairs' && (
            <div className="flex flex-wrap gap-2">
              <button
                type="button"
                onClick={() => setMediumTab('both')}
                className={`rounded-full px-4 py-1.5 text-sm font-semibold border dark:border-slate-700 transition ${
                  mediumTab === 'both'
                    ? 'bg-navy text-white border-navy'
                    : 'bg-white dark:bg-slate-800 text-navy dark:text-white'
                }`}
              >
                All ({classGrouped.tamilBooks.length + classGrouped.englishBooks.length})
              </button>
              <button
                type="button"
                onClick={() => setMediumTab('tamil')}
                className={`rounded-full px-4 py-1.5 text-sm font-semibold border dark:border-slate-700 transition ${
                  mediumTab === 'tamil'
                    ? 'bg-navy text-white border-navy'
                    : 'bg-white dark:bg-slate-800 text-navy dark:text-white'
                }`}
              >
                தமிழ் வழி · Tamil Medium ({classGrouped.tamilBooks.length})
              </button>
              <button
                type="button"
                onClick={() => setMediumTab('english')}
                className={`rounded-full px-4 py-1.5 text-sm font-semibold border dark:border-slate-700 transition ${
                  mediumTab === 'english'
                    ? 'bg-navy text-white border-navy'
                    : 'bg-white dark:bg-slate-800 text-navy dark:text-white'
                }`}
              >
                English Medium ({classGrouped.englishBooks.length})
              </button>
            </div>
          )}

          {/* Tamil Medium Section */}
          {selectedClass !== 'Current Affairs' && (mediumTab === 'both' || mediumTab === 'tamil') && (
            <section className="space-y-3" aria-label="Tamil Medium Books">
              <div className="flex items-center justify-between bg-amber-50 dark:bg-slate-800 border border-amber-200 dark:border-slate-700 rounded-2xl px-4 py-3">
                <div>
                  <h2 className="font-extrabold text-navy dark:text-white text-base">
                    தமிழ் வழி · Tamil Medium Books
                  </h2>
                  <p className="text-xs text-gray-600 dark:text-slate-400">
                    Samacheer Kalvi {selectedClass} textbooks in Tamil Medium
                  </p>
                </div>
                <span className="bg-navy text-white text-xs font-bold rounded-full px-3 py-1 shrink-0">
                  {classGrouped.tamilBooks.length} books
                </span>
              </div>

              {classGrouped.tamilBooks.length === 0 ? (
                <p className="text-sm text-gray-500 px-1">No Tamil Medium books match this filter.</p>
              ) : (
                <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-4">
                  {classGrouped.tamilBooks.map((item) => (
                    <ResourceCard key={item.id} item={item} onToggle={toggleStatus} />
                  ))}
                </div>
              )}
            </section>
          )}

          {/* English Medium Section */}
          {selectedClass !== 'Current Affairs' && (mediumTab === 'both' || mediumTab === 'english') && (
            <section className="space-y-3" aria-label="English Medium Books">
              <div className="flex items-center justify-between bg-blue-50 dark:bg-slate-800 border border-blue-200 dark:border-slate-700 rounded-2xl px-4 py-3">
                <div>
                  <h2 className="font-extrabold text-navy dark:text-white text-base">
                    English Medium Books
                  </h2>
                  <p className="text-xs text-gray-600 dark:text-slate-400">
                    Samacheer Kalvi {selectedClass} textbooks in English Medium
                  </p>
                </div>
                <span className="bg-navy text-white text-xs font-bold rounded-full px-3 py-1 shrink-0">
                  {classGrouped.englishBooks.length} books
                </span>
              </div>

              {classGrouped.englishBooks.length === 0 ? (
                <p className="text-sm text-gray-500 px-1">No English Medium books match this filter.</p>
              ) : (
                <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-4">
                  {classGrouped.englishBooks.map((item) => (
                    <ResourceCard key={item.id} item={item} onToggle={toggleStatus} />
                  ))}
                </div>
              )}
            </section>
          )}

          {/* Extra Notes / Master Pack / Current Affairs */}
          {classGrouped.extraNotes.length > 0 && mediumTab === 'both' && (
            <section className="space-y-3">
              <div className="flex items-center justify-between bg-white dark:bg-slate-800 border dark:border-slate-700 rounded-2xl px-4 py-3">
                <div>
                  <h2 className="font-extrabold text-navy dark:text-white text-base">
                    {selectedClass === 'Current Affairs' ? 'Current Affairs Updates' : `${selectedClass} Master Pack & Extra Notes`}
                  </h2>
                  <p className="text-xs text-gray-500 dark:text-slate-400">
                    Q&amp;A packs, flowcharts, and revision files
                  </p>
                </div>
                <span className="bg-gray-100 dark:bg-slate-700 text-navy dark:text-white text-xs font-bold rounded-full px-3 py-1 shrink-0">
                  {classGrouped.extraNotes.length} files
                </span>
              </div>
              <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-4">
                {classGrouped.extraNotes.map((item) => (
                  <ResourceCard key={item.id} item={item} onToggle={toggleStatus} />
                ))}
              </div>
            </section>
          )}
        </div>
      ) : (
        /* ---------- CLASS FOLDERS GRID VIEW ---------- */
        <div className="space-y-5">
          <input
            value={search}
            onChange={(e) => setSearch(e.target.value)}
            placeholder="Search any book by name, class (e.g. 6th, 10th) or subject..."
            className="w-full border dark:border-slate-700 rounded-xl px-4 py-2.5 text-sm bg-white dark:bg-slate-800 dark:text-white focus:outline-none focus:ring-2 ring-navy/30"
          />

          {showSearchResults ? (
            <div className="space-y-3">
              <p className="text-xs text-gray-500 dark:text-slate-400">
                Showing <b>{classGrouped.all.length}</b> matching resources
              </p>
              {classGrouped.all.length === 0 ? (
                <div className="bg-white dark:bg-slate-800 rounded-2xl p-6 text-center text-sm text-gray-500">
                  No books matched. Clear search to see 6th–12th Book folders.
                </div>
              ) : (
                <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-4">
                  {classGrouped.all.map((item) => (
                    <ResourceCard key={item.id} item={item} onToggle={toggleStatus} />
                  ))}
                </div>
              )}
            </div>
          ) : (
            <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-4">
              {folderCards.map((folder) => {
                const donePct = folder.total > 0 ? Math.round((folder.doneCount / folder.total) * 100) : 0
                return (
                  <button
                    key={folder.key}
                    type="button"
                    onClick={() => openClassFolder(folder.key)}
                    className="bg-white dark:bg-slate-800 rounded-2xl p-5 shadow-sm border border-gray-100 dark:border-slate-700 hover:border-navy dark:hover:border-accent text-left flex flex-col transition group"
                  >
                    <div className="flex items-center justify-between w-full mb-3">
                      <div className="w-12 h-12 rounded-2xl bg-orange-100 flex items-center justify-center text-2xl">
                        {folder.icon}
                      </div>
                      <span className="text-xs font-bold bg-cream dark:bg-slate-700 text-navy dark:text-white rounded-full px-3 py-1">
                        {folder.total} files
                      </span>
                    </div>

                    <h2 className="text-lg font-extrabold text-navy dark:text-white group-hover:underline">
                      {folder.label}
                    </h2>
                    <p className="text-xs text-gray-500 dark:text-slate-400 mt-1 mb-3">
                      {folder.sub}
                    </p>

                    {folder.key !== 'Current Affairs' && (
                      <div className="flex flex-wrap gap-1.5 mb-3">
                        <span className="text-[11px] bg-amber-100 text-amber-900 rounded-full px-2.5 py-0.5 font-semibold">
                          Tamil: {folder.tamilPdfCount}
                        </span>
                        <span className="text-[11px] bg-blue-100 text-blue-900 rounded-full px-2.5 py-0.5 font-semibold">
                          English: {folder.engPdfCount}
                        </span>
                      </div>
                    )}

                    <div className="mt-auto w-full pt-2 border-t dark:border-slate-700">
                      <div className="flex justify-between text-[11px] text-gray-400 mb-1">
                        <span>{folder.doneCount} / {folder.total} done</span>
                        <span className="font-bold text-navy dark:text-accent">Open Books →</span>
                      </div>
                      <div className="w-full h-1.5 bg-gray-100 dark:bg-slate-700 rounded-full overflow-hidden">
                        <div className="h-full bg-accent rounded-full" style={{ width: `${donePct}%` }} />
                      </div>
                    </div>
                  </button>
                )
              })}
            </div>
          )}
        </div>
      )}
    </div>
  )
}
