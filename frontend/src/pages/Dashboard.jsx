import { useEffect, useState } from 'react'
import { useNavigate } from 'react-router-dom'
import { api } from '../api'

const weekLabels = ['M', 'T', 'W', 'T', 'F', 'S', 'S']

export default function Dashboard({ user, onStreakSync }) {
  const navigate = useNavigate()
  const [data, setData] = useState(null)
  const [picked, setPicked] = useState(null)
  const [submitted, setSubmitted] = useState(false)
  const [submitting, setSubmitting] = useState(false)

  useEffect(() => {
    api.getDashboard().then((d) => {
      setData(d)
      if (d.todayQuestion?.submitted) {
        setPicked(d.todayQuestion.submitted.selectedIdx)
        setSubmitted(true)
      }
    }).catch(() => {})
  }, [])

  const submitDaily = async () => {
    if (picked === null || !data?.todayQuestion) return
    setSubmitting(true)
    try {
      const res = await api.answerDaily({
        questionId: data.todayQuestion.id,
        selectedIdx: picked,
      })
      setSubmitted(true)
      setData((prev) => prev ? {
        ...prev,
        streakDays: res.streakDays,
        bestStreak: res.bestStreak,
        weekActivity: res.weekActivity,
        dailyDoneCount: Math.max(prev.dailyDoneCount || 0, 1),
      } : prev)
      if (onStreakSync) onStreakSync()
    } finally {
      setSubmitting(false)
    }
  }

  const firstName = user?.name?.split(' ')[0] || 'Aspirant'
  const dq = data?.todayQuestion
  const week = data?.weekActivity || [false, false, false, false, false, false, false]
  const streak = data?.streakDays ?? 0

  return (
    <div className="space-y-6">
      <div>
        <h1 className="text-2xl font-extrabold text-navy dark:text-white">Vanakkam, {firstName}</h1>
        <p className="text-sm text-gray-500 dark:text-slate-400">
          {data ? `${data.dailyDoneCount} of ${data.dailyTotalCount} daily questions done.` : 'Loading today’s goal...'}{' '}
          Keep your streak going. 🔥 {streak} {streak === 1 ? 'day' : 'days'}
        </p>
      </div>

      {/* New update banner */}
      <div className="bg-navy text-white rounded-2xl p-4 flex gap-3 items-center justify-between flex-wrap">
        <div className="flex gap-3 items-start">
          <span className="bg-accent text-navy text-xs font-bold rounded-full px-2.5 py-0.5 shrink-0">New</span>
          <p className="text-sm">
            {data?.banner?.text || 'Samacheer 6th–12th Google Drive books and TNPSC MCQ mock tests are ready.'}
          </p>
        </div>
        <button
          type="button"
          onClick={() => navigate('/resources')}
          className="bg-accent text-navy rounded-xl px-3.5 py-1.5 text-xs font-bold shrink-0"
        >
          Open Books →
        </button>
      </div>

      {/* Daily question */}
      {dq && (
        <section className="bg-white dark:bg-slate-800 rounded-2xl p-5 shadow-sm">
          <div className="flex justify-between items-center mb-3">
            <p className="text-xs font-bold tracking-widest text-gray-400">TODAY&apos;S DAILY QUESTION</p>
            <span className="text-xs bg-amber-100 text-amber-800 rounded-full px-3 py-1 font-semibold">{dq.tag}</span>
          </div>
          <p className="font-bold text-navy dark:text-white mb-4 leading-relaxed">{dq.q}</p>
          <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
            {dq.options.map((o, i) => {
              let cls = 'border dark:border-slate-600 rounded-xl py-3 text-sm font-medium text-left px-4 hover:bg-gray-50 dark:hover:bg-slate-700 transition'
              if (submitted) {
                if (i === dq.answer) cls = 'border border-green-500 bg-green-50 text-green-800 rounded-xl py-3 text-sm font-semibold text-left px-4'
                else if (i === picked) cls = 'border border-red-400 bg-red-50 text-red-700 rounded-xl py-3 text-sm font-medium text-left px-4'
              } else if (picked === i) {
                cls = 'border border-navy bg-navy text-white rounded-xl py-3 text-sm font-medium text-left px-4'
              }
              return (
                <button
                  key={i}
                  type="button"
                  disabled={submitted}
                  onClick={() => setPicked(i)}
                  className={cls}
                >
                  {o}
                </button>
              )
            })}
          </div>
          {!submitted ? (
            <button
              type="button"
              onClick={submitDaily}
              disabled={picked === null || submitting}
              className="mt-4 w-full bg-navy text-white rounded-xl py-3 font-semibold disabled:opacity-40"
            >
              {submitting ? 'Checking...' : 'Submit'}
            </button>
          ) : (
            <p className="mt-3 text-sm font-semibold text-green-600 dark:text-green-400">
              Correct answer: {dq.options[dq.answer]} ✓
            </p>
          )}
        </section>
      )}

      {/* Continue where you left off (Samacheer Book from Google Drive) */}
      <section className="bg-white dark:bg-slate-800 rounded-2xl p-5 shadow-sm flex items-center gap-4 flex-wrap sm:flex-nowrap">
        <div className="w-12 h-12 rounded-xl bg-orange-100 flex items-center justify-center text-2xl shrink-0">📚</div>
        <div className="flex-1 min-w-[180px]">
          <p className="font-bold text-navy dark:text-white">
            {data?.resumeResource?.title || 'TNPSC Samacheer Textbooks (Google Drive)'}
          </p>
          <p className="text-sm text-gray-500 dark:text-slate-400">
            {data?.resumeResource?.meta || '6th to 12th Std · Tamil & English Medium PDFs'}
          </p>
        </div>
        <div className="flex gap-2">
          {data?.resumeResource?.id && (
            <button
              type="button"
              onClick={() => navigate(`/resources/view/${encodeURIComponent(data.resumeResource.id)}`)}
              className="bg-navy text-white rounded-xl px-4 py-2 text-sm font-semibold"
            >
              Open Book
            </button>
          )}
          <button
            type="button"
            onClick={() => navigate('/resources')}
            className="border dark:border-slate-600 rounded-xl px-4 py-2 text-sm font-semibold text-navy dark:text-white"
          >
            All books
          </button>
        </div>
      </section>

      {/* Progress summary */}
      <div className="grid grid-cols-3 gap-3">
        <div className="bg-white dark:bg-slate-800 rounded-2xl p-4 text-center shadow-sm">
          <p className="text-2xl font-extrabold text-navy dark:text-white">{data?.testsAttended ?? 0}</p>
          <p className="text-xs text-gray-400">Tests attended</p>
        </div>
        <div className="bg-white dark:bg-slate-800 rounded-2xl p-4 text-center shadow-sm">
          <p className="text-2xl font-extrabold text-navy dark:text-white">
            {data?.testsAttended ? `${data.avgScore}%` : '—'}
          </p>
          <p className="text-xs text-gray-400">Average score</p>
        </div>
        <div className="bg-white dark:bg-slate-800 rounded-2xl p-4 text-center shadow-sm">
          <p className="text-2xl font-extrabold text-navy dark:text-white">
            {data?.testsAttended ? `${data.overallAccuracy}%` : '—'}
          </p>
          <p className="text-xs text-gray-400">Accuracy</p>
        </div>
      </div>

      {/* Streak */}
      <section className="bg-navy text-white rounded-2xl p-5">
        <div className="flex items-center gap-2">
          <span className="text-4xl font-extrabold">{streak}</span>
          <span>🔥 {streak === 1 ? 'day' : 'days'} in a row</span>
        </div>
        <div className="flex gap-2 mt-4">
          {weekLabels.map((d, i) => {
            const done = week[i]
            return (
              <div key={i} className="flex-1 text-center">
                <p className="text-xs opacity-60 mb-1">{d}</p>
                {done ? (
                  <div className="bg-accent text-navy rounded-lg py-2 text-sm font-bold">✓</div>
                ) : (
                  <div className="border border-dashed border-white/30 rounded-lg py-2 text-sm opacity-70">★</div>
                )}
              </div>
            )
          })}
        </div>
        <p className="text-xs opacity-70 mt-3">
          Best streak: {data?.bestStreak ?? streak} days. Solve today&apos;s question or complete a test to build your streak.
        </p>
      </section>

      {/* Last test */}
      <section className="bg-white dark:bg-slate-800 rounded-2xl p-5 shadow-sm">
        <p className="text-xs font-bold tracking-widest text-gray-400 mb-2">LAST TEST</p>
        {data?.lastTest ? (
          <>
            <p className="font-bold text-navy dark:text-white">{data.lastTest.title}</p>
            <p className="text-sm text-gray-500 dark:text-slate-400">
              Scored {data.lastTest.score} of {data.lastTest.total} ({data.lastTest.accuracyPct}%) · {data.lastTest.durationText}
            </p>
            <div className="flex gap-3 mt-3">
              <button
                type="button"
                onClick={() => navigate(`/result?attempt=${encodeURIComponent(data.lastTest.attemptId)}`)}
                className="flex-1 bg-navy text-white rounded-xl py-2.5 text-sm font-semibold"
              >
                View result
              </button>
              <button
                type="button"
                onClick={() => navigate('/progress')}
                className="flex-1 border dark:border-slate-600 rounded-xl py-2.5 text-sm font-semibold text-navy dark:text-white"
              >
                Full analytics
              </button>
            </div>
          </>
        ) : (
          <>
            <p className="font-bold text-navy dark:text-white">No tests completed yet</p>
            <p className="text-sm text-gray-500 dark:text-slate-400">Take a quick practice set or full mock exam to track your score.</p>
            <div className="flex gap-3 mt-3">
              <button
                type="button"
                onClick={() => navigate('/tests')}
                className="flex-1 bg-navy text-white rounded-xl py-2.5 text-sm font-semibold"
              >
                Start a test →
              </button>
              <button
                type="button"
                onClick={() => navigate('/daily')}
                className="flex-1 border dark:border-slate-600 rounded-xl py-2.5 text-sm font-semibold text-navy dark:text-white"
              >
                Daily questions
              </button>
            </div>
          </>
        )}
      </section>
    </div>
  )
}
