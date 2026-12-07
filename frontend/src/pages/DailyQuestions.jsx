import { useEffect, useState } from 'react'
import { api } from '../api'

const weekLabels = ['M', 'T', 'W', 'T', 'F', 'S', 'S']

export default function DailyQuestions({ onStreakSync }) {
  const [data, setData] = useState(null)
  const [picked, setPicked] = useState({})
  const [submitted, setSubmitted] = useState({})
  const [busyId, setBusyId] = useState('')

  useEffect(() => {
    api.getDaily()
      .then((res) => {
        setData(res)
        const p = {}
        const s = {}
        for (const q of res.questions || []) {
          if (q.submitted) {
            p[q.id] = q.submitted.selectedIdx
            s[q.id] = true
          }
        }
        setPicked(p)
        setSubmitted(s)
      })
      .catch(() => {})
  }, [])

  const submitAnswer = async (qid) => {
    const idx = picked[qid]
    if (idx === undefined) return
    setBusyId(qid)
    try {
      const res = await api.answerDaily({ questionId: qid, selectedIdx: idx })
      setSubmitted((prev) => ({ ...prev, [qid]: true }))
      setData((prev) => prev ? {
        ...prev,
        doneCount: Object.keys({ ...submitted, [qid]: true }).length,
        streakDays: res.streakDays,
        weekActivity: res.weekActivity,
        leaderboard: res.leaderboard,
      } : prev)
      if (onStreakSync) onStreakSync()
    } finally {
      setBusyId('')
    }
  }

  const questions = data?.questions || []
  const week = data?.weekActivity || [false, false, false, false, false, false, false]
  const leaderboard = data?.leaderboard || []
  const rankIcons = ['🥇', '🥈', '🥉', '4️⃣', '5️⃣']

  return (
    <div className="space-y-5">
      <div>
        <h1 className="text-2xl font-extrabold text-navy dark:text-white">Daily Questions</h1>
        <p className="text-sm text-gray-500 dark:text-slate-400">
          Daily TNPSC challenge — {Object.keys(submitted).length} of {questions.length} done today
        </p>
      </div>

      {questions.map((q) => {
        const isSubmitted = !!submitted[q.id]
        return (
          <section key={q.id} className="bg-white dark:bg-slate-800 rounded-2xl p-5 shadow-sm">
            <div className="flex justify-between items-center mb-3">
              <span className="text-xs bg-amber-100 text-amber-800 rounded-full px-3 py-1 font-semibold">{q.tag}</span>
              {isSubmitted && (
                picked[q.id] === q.answer
                  ? <span className="text-sm font-bold text-green-600">Correct ✓ (+10 pts)</span>
                  : <span className="text-sm font-bold text-red-500">Wrong ✗ (+2 pts)</span>
              )}
            </div>
            <p className="font-bold text-navy dark:text-white mb-4 leading-relaxed">{q.q}</p>
            <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
              {q.options.map((o, i) => {
                let cls = 'border dark:border-slate-600 rounded-xl py-3 px-4 text-sm font-medium text-left hover:bg-gray-50 dark:hover:bg-slate-700'
                if (isSubmitted) {
                  if (i === q.answer) cls = 'border border-green-500 bg-green-50 text-green-800 rounded-xl py-3 px-4 text-sm font-semibold text-left'
                  else if (picked[q.id] === i) cls = 'border border-red-400 bg-red-50 text-red-700 rounded-xl py-3 px-4 text-sm font-medium text-left'
                  else cls += ' opacity-50'
                } else if (picked[q.id] === i) {
                  cls = 'border border-navy bg-navy text-white rounded-xl py-3 px-4 text-sm font-medium text-left'
                }
                return (
                  <button
                    key={i}
                    type="button"
                    disabled={isSubmitted}
                    onClick={() => setPicked({ ...picked, [q.id]: i })}
                    className={cls}
                  >
                    {o}
                  </button>
                )
              })}
            </div>
            {!isSubmitted && (
              <button
                type="button"
                onClick={() => submitAnswer(q.id)}
                disabled={picked[q.id] === undefined || busyId === q.id}
                className="mt-4 w-full bg-navy text-white rounded-xl py-2.5 text-sm font-semibold disabled:opacity-40"
              >
                {busyId === q.id ? 'Checking...' : 'Submit'}
              </button>
            )}
          </section>
        )
      })}

      {/* Streak */}
      <section className="bg-navy text-white rounded-2xl p-5">
        <div className="flex items-center gap-2 mb-4">
          <span className="text-3xl font-extrabold">{data?.streakDays ?? 0}</span>
          <span>🔥 {data?.streakDays === 1 ? 'day' : 'days'}</span>
        </div>
        <div className="flex gap-2">
          {weekLabels.map((d, i) => (
            <div key={i} className="flex-1 text-center">
              <p className="text-xs opacity-60 mb-1">{d}</p>
              {week[i] ? (
                <div className="bg-accent text-navy rounded-lg py-2 text-sm font-bold">✓</div>
              ) : (
                <div className="border border-dashed border-accent/60 text-accent rounded-lg py-2 text-sm">Today</div>
              )}
            </div>
          ))}
        </div>
      </section>

      {/* Leaderboard */}
      <section className="bg-white dark:bg-slate-800 rounded-2xl p-5 shadow-sm">
        <p className="text-xs font-bold tracking-widest text-gray-400 mb-3">THIS WEEK LEADERBOARD (LIVE DB)</p>
        {leaderboard.length === 0 ? (
          <p className="text-sm text-gray-500">Complete daily questions or tests to appear on this week&apos;s leaderboard.</p>
        ) : (
          leaderboard.map((row, idx) => (
            <div key={idx} className="flex items-center justify-between py-2.5 border-b dark:border-slate-700 last:border-0 text-sm">
              <span className="flex items-center gap-2">
                <span>{rankIcons[idx] || `#${row.rank}`}</span>
                <b className={`${row.isYou ? 'text-accent' : 'text-navy dark:text-white'}`}>{row.name}</b>
              </span>
              <span className="text-gray-500 dark:text-slate-400 font-semibold">{row.points} pts</span>
            </div>
          ))
        )}
      </section>
    </div>
  )
}
