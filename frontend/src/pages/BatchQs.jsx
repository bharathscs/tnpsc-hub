import { useEffect, useState } from 'react'
import { api } from '../api'

export default function BatchQs() {
  const [quizMode, setQuizMode] = useState(false)
  const [revealed, setRevealed] = useState({})
  const [subject, setSubject] = useState('All')
  const [search, setSearch] = useState('')
  const [limit, setLimit] = useState(40)
  const [subjects, setSubjects] = useState(['All'])
  const [items, setItems] = useState([])
  const [matchingCount, setMatchingCount] = useState(0)
  const [totalCount, setTotalCount] = useState(0)
  const [loading, setLoading] = useState(true)

  useEffect(() => {
    setLoading(true)
    api.getBatchQuestions({ subject, q: search, limit })
      .then((res) => {
        setItems(res.items || [])
        setMatchingCount(res.matchingCount || 0)
        setTotalCount(res.totalCount || 0)
        setSubjects(['All', ...(res.subjects || [])])
      })
      .catch(() => {})
      .finally(() => setLoading(false))
  }, [subject, search, limit])

  return (
    <div className="space-y-4">
      <div>
        <h1 className="text-2xl font-extrabold text-navy dark:text-white">Batch Repeated Qs</h1>
        <p className="text-sm text-gray-500 dark:text-slate-400">
          2,263 TNPSC previous year &amp; important questions across 8 subjects
        </p>
      </div>

      <div className="flex flex-wrap gap-2">
        <button
          type="button"
          onClick={() => setQuizMode(false)}
          className={`border dark:border-slate-700 rounded-lg px-4 py-2 text-sm font-semibold ${
            !quizMode ? 'bg-navy text-white' : 'bg-white dark:bg-slate-800 dark:text-white'
          }`}
        >
          Read mode
        </button>
        <button
          type="button"
          onClick={() => setQuizMode(true)}
          className={`border dark:border-slate-700 rounded-lg px-4 py-2 text-sm font-semibold ${
            quizMode ? 'bg-navy text-white' : 'bg-white dark:bg-slate-800 dark:text-white'
          }`}
        >
          Quiz mode
        </button>
      </div>

      <div className="flex flex-wrap gap-2">
        <select
          aria-label="Filter subject"
          value={subject}
          onChange={(e) => { setSubject(e.target.value); setLimit(40) }}
          className="border dark:border-slate-700 rounded-lg px-3 py-2 text-sm bg-white dark:bg-slate-800 text-navy dark:text-white"
        >
          {subjects.map((s) => <option key={s}>{s}</option>)}
        </select>
        <input
          value={search}
          onChange={(e) => { setSearch(e.target.value); setLimit(40) }}
          placeholder="Search question in Tamil or English..."
          className="border dark:border-slate-700 rounded-lg px-3 py-2 text-sm flex-1 min-w-[180px] bg-white dark:bg-slate-800 dark:text-white focus:outline-none focus:ring-2 ring-navy/30"
        />
      </div>

      <p className="text-sm text-gray-500 dark:text-slate-400">
        Showing {items.length} of {matchingCount} matching questions ({totalCount} total in bank)
      </p>

      {loading ? (
        <div className="bg-white dark:bg-slate-800 rounded-2xl p-6 text-center text-sm text-gray-500">
          Loading questions...
        </div>
      ) : (
        <div className="space-y-4">
          {items.map((r, idx) => {
            const isOpen = !!revealed[r.id || idx]
            const key = r.id || idx
            return (
              <div key={key} className="bg-white dark:bg-slate-800 rounded-2xl p-5 shadow-sm">
                <div className="flex flex-wrap gap-2 mb-3">
                  <span className="text-xs bg-red-100 text-red-700 rounded-full px-3 py-1 font-bold">
                    # {r.id}
                  </span>
                  <span className="text-xs bg-amber-100 text-amber-800 rounded-full px-3 py-1 font-semibold">
                    {r.repeatedTag}
                  </span>
                  <span className="text-xs bg-gray-100 dark:bg-slate-700 text-gray-700 dark:text-slate-200 rounded-full px-3 py-1">
                    {r.subject}
                  </span>
                </div>
                <p className="font-bold text-navy dark:text-white mb-3 leading-relaxed">{r.q}</p>

                {Array.isArray(r.options) && r.options.length === 4 && (
                  <div className="grid grid-cols-1 sm:grid-cols-2 gap-2">
                    {r.options.map((o, i) => {
                      const isRight = i === r.answerIndex
                      return (
                        <div
                          key={i}
                          className={`border dark:border-slate-600 rounded-xl px-4 py-3 text-sm ${
                            (!quizMode || isOpen) && isRight
                              ? 'border-green-500 bg-green-50 text-green-800 font-semibold'
                              : 'bg-gray-50 dark:bg-slate-700/50 dark:text-slate-200'
                          }`}
                        >
                          <b className="mr-1.5">{String.fromCharCode(65 + i)}</b> {o}
                        </div>
                      )
                    })}
                  </div>
                )}

                {quizMode && (
                  <button
                    type="button"
                    onClick={() => setRevealed({ ...revealed, [key]: !isOpen })}
                    className="mt-3 text-sm font-semibold text-navy dark:text-accent hover:underline"
                  >
                    {isOpen ? 'Hide answer' : 'Show answer'}
                  </button>
                )}

                {(!quizMode || isOpen) && (
                  <p className="text-sm text-green-700 dark:text-green-400 font-semibold mt-3">
                    Answer: {r.answer}{' '}
                    {r.explanation && (
                      <span className="text-gray-500 dark:text-slate-400 font-normal">· {r.explanation}</span>
                    )}
                  </p>
                )}
              </div>
            )
          })}

          {items.length < matchingCount && (
            <button
              type="button"
              onClick={() => setLimit((prev) => prev + 40)}
              className="w-full bg-white dark:bg-slate-800 border dark:border-slate-700 rounded-xl py-3 text-sm font-semibold text-navy dark:text-white hover:bg-gray-50"
            >
              Show more questions ({matchingCount - items.length} remaining)
            </button>
          )}
        </div>
      )}
    </div>
  )
}
