import { useEffect, useState } from 'react'
import { useLocation, useNavigate, useSearchParams } from 'react-router-dom'
import { api } from '../api'

export default function TestResult() {
  const { state } = useLocation()
  const [params] = useSearchParams()
  const navigate = useNavigate()
  const [result, setResult] = useState(state || null)
  const [loading, setLoading] = useState(!state)

  useEffect(() => {
    const attemptId = params.get('attempt')
    if (!state && attemptId) {
      api.getAttempt(attemptId)
        .then(setResult)
        .catch(() => {})
        .finally(() => setLoading(false))
    } else {
      setLoading(false)
    }
  }, [state, params])

  if (loading) {
    return (
      <div className="bg-white dark:bg-slate-800 rounded-2xl p-6 text-center text-sm text-gray-500">
        Loading test result...
      </div>
    )
  }

  if (!result) {
    return (
      <div className="bg-white dark:bg-slate-800 rounded-2xl p-6 text-center space-y-3">
        <p className="font-bold text-navy dark:text-white">No test result selected yet</p>
        <button type="button" onClick={() => navigate('/tests')} className="bg-navy text-white rounded-xl px-4 py-2 text-sm font-semibold">
          Go to MCQ &amp; Tests
        </button>
      </div>
    )
  }

  const score = result.score ?? 0
  const total = result.total ?? 0
  const pct = result.accuracyPct ?? (total > 0 ? Math.round((score / total) * 100) : 0)
  const mins = Math.max(1, Math.round((result.durationSec ?? 60) / 60))
  const review = result.review || []
  const subjects = result.subjects || []

  return (
    <div className="space-y-5 max-w-2xl mx-auto">
      {/* Score card */}
      <div className="bg-navy text-white rounded-2xl p-6 text-center">
        <p className="text-xs font-bold tracking-widest opacity-60 mb-1">YOUR SCORE · {result.title}</p>
        <p className="text-5xl font-extrabold">
          {score}<span className="text-xl opacity-50"> / {total}</span>
        </p>
        <p className="text-accent font-bold mt-1">{pct}%</p>
        <div className="flex justify-center gap-6 mt-4 text-sm">
          <span>⏱ Time: {mins} min</span>
          <span>📝 Attempted: {result.attempted ?? review.filter((r) => r.userAnswer !== null && r.userAnswer !== undefined).length} of {total}</span>
        </div>
      </div>

      {/* Subject chips */}
      {subjects.length > 0 && (
        <div className="flex flex-wrap gap-2">
          {subjects.map((s) => (
            <span key={s} className="bg-white dark:bg-slate-800 border dark:border-slate-700 rounded-full px-4 py-1.5 text-sm text-navy dark:text-white">
              {s}
            </span>
          ))}
        </div>
      )}

      {/* Review */}
      <p className="font-bold text-navy dark:text-white">Review answers</p>
      <div className="space-y-3">
        {review.map((q, i) => {
          const correct = !!q.correct
          const ua = q.userAnswer
          return (
            <div
              key={q.id || i}
              className={`bg-white dark:bg-slate-800 rounded-2xl p-4 shadow-sm border-l-4 ${
                correct ? 'border-green-500' : 'border-red-400'
              }`}
            >
              <p className="text-xs text-gray-400">Q{i + 1} · {q.subject}</p>
              <p className="font-semibold text-navy dark:text-white mt-1 leading-relaxed">{q.text}</p>
              <p className="text-sm mt-2">
                {correct ? (
                  <span className="text-green-600 font-semibold">Answer: {q.options?.[q.answer]} ✓</span>
                ) : (
                  <>
                    <span className="text-red-500 font-semibold">
                      Your answer: {ua !== null && ua !== undefined ? q.options?.[ua] : 'Skipped'}
                    </span>
                    <span className="text-green-600 font-semibold ml-3">
                      Correct: {q.options?.[q.answer]}
                    </span>
                  </>
                )}
              </p>
              {q.explanation && <p className="text-xs text-gray-500 dark:text-slate-400 mt-1">💡 {q.explanation}</p>}
            </div>
          )
        })}
      </div>

      <div className="flex gap-3">
        {result.testId && (
          <button
            type="button"
            onClick={() => navigate(`/test/${encodeURIComponent(result.testId)}`)}
            className="flex-1 border dark:border-slate-700 rounded-xl py-3 font-semibold text-navy dark:text-white"
          >
            Retry test
          </button>
        )}
        <button
          type="button"
          onClick={() => navigate('/tests')}
          className="flex-1 bg-navy text-white rounded-xl py-3 font-semibold"
        >
          Back to tests
        </button>
      </div>
    </div>
  )
}
