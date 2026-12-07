import { useEffect, useRef, useState } from 'react'
import { useNavigate, useParams } from 'react-router-dom'
import { api } from '../api'

export default function TestRunner({ onSubmitted }) {
  const { id } = useParams()
  const navigate = useNavigate()
  const [test, setTest] = useState(null)
  const [loading, setLoading] = useState(true)
  const [error, setError] = useState('')
  const [current, setCurrent] = useState(0)
  const [answers, setAnswers] = useState({})
  const [marked, setMarked] = useState({})
  const [skipped, setSkipped] = useState({})
  const [seconds, setSeconds] = useState(0)
  const [submitting, setSubmitting] = useState(false)
  const submittedOnce = useRef(false)

  useEffect(() => {
    submittedOnce.current = false
    setLoading(true)
    setError('')
    setCurrent(0)
    setAnswers({})
    setMarked({})
    setSkipped({})
    api.getTestById(id)
      .then((res) => {
        setTest(res)
        setSeconds(res.duration || 600)
      })
      .catch((err) => setError(err.message))
      .finally(() => setLoading(false))
  }, [id])

  const submit = async () => {
    if (!test || submittedOnce.current) return
    submittedOnce.current = true
    setSubmitting(true)
    try {
      const timeUsed = Math.max(1, (test.duration || 600) - seconds)
      const res = await api.submitTest({
        testId: test.id,
        durationSec: timeUsed,
        answers,
      })
      if (onSubmitted) onSubmitted()
      navigate(`/result?attempt=${encodeURIComponent(res.attemptId)}`, { state: res, replace: true })
    } catch (err) {
      submittedOnce.current = false
      setSubmitting(false)
      setError(err.message)
    }
  }

  useEffect(() => {
    if (!test || loading) return
    const t = setInterval(() => setSeconds((s) => Math.max(0, s - 1)), 1000)
    return () => clearInterval(t)
  }, [test, loading])

  useEffect(() => {
    if (test && !loading && seconds === 0 && !submittedOnce.current) {
      submit()
    }
  }, [seconds, test, loading])

  if (loading) {
    return (
      <div className="bg-white dark:bg-slate-800 rounded-2xl p-6 text-center text-sm text-gray-500">
        Loading test paper...
      </div>
    )
  }

  if (error || !test || !test.questions?.length) {
    return (
      <div className="bg-white dark:bg-slate-800 rounded-2xl p-6 text-center space-y-3">
        <p className="text-red-600 font-semibold">{error || 'Test paper unavailable'}</p>
        <button type="button" onClick={() => navigate('/tests')} className="bg-navy text-white rounded-xl px-4 py-2 text-sm font-semibold">
          ← Back to tests
        </button>
      </div>
    )
  }

  const q = test.questions[current]
  const answeredCount = Object.keys(answers).length
  const mm = String(Math.floor(seconds / 60)).padStart(2, '0')
  const ss = String(seconds % 60).padStart(2, '0')
  const isPractice = test.mode === 'practice'
  const chosenIdx = answers[q.id]

  const pick = (i) => {
    if (isPractice && chosenIdx !== undefined) return
    setAnswers((prev) => ({ ...prev, [q.id]: i }))
    setSkipped((prev) => ({ ...prev, [q.id]: false }))
  }

  return (
    <div className="space-y-4">
      <div className="flex items-center justify-between bg-white dark:bg-slate-800 rounded-2xl p-3 shadow-sm">
        <button type="button" onClick={() => navigate('/tests')} className="text-sm text-gray-500 dark:text-slate-300 font-medium">
          ← Back to tests
        </button>
        <span className="text-sm font-bold text-navy dark:text-white">⏱ {mm}:{ss}</span>
        <button
          type="button"
          disabled={submitting}
          onClick={submit}
          className="bg-red-500 text-white rounded-xl px-4 py-1.5 text-sm font-semibold disabled:opacity-50"
        >
          {submitting ? 'Submitting...' : 'Submit test'}
        </button>
      </div>

      <div className="flex flex-col lg:flex-row gap-4">
        {/* Question area */}
        <div className="flex-1 bg-white dark:bg-slate-800 rounded-2xl p-5 shadow-sm">
          <div className="flex items-center justify-between gap-2 flex-wrap">
            <p className="text-xs font-bold tracking-widest text-gray-400">
              QUESTION {current + 1} OF {test.questions.length}
            </p>
            <span className="text-xs bg-gray-100 dark:bg-slate-700 text-navy dark:text-white rounded-full px-3 py-1 font-medium">
              {q.subject}
            </span>
          </div>

          <p className="font-bold text-lg text-navy dark:text-white mt-3 mb-5 leading-relaxed">{q.text}</p>

          <div className="space-y-3">
            {q.options.map((o, i) => {
              const chosen = chosenIdx === i
              let cls = 'w-full border dark:border-slate-600 rounded-xl py-3 px-4 text-left font-medium transition'
              if (isPractice && chosenIdx !== undefined) {
                if (i === q.answer) cls += ' border-green-500 bg-green-50 text-green-800 font-semibold'
                else if (chosen) cls += ' border-red-400 bg-red-50 text-red-700'
              } else if (chosen) {
                cls += ' border-navy bg-navy text-white'
              } else {
                cls += ' hover:bg-gray-50 dark:hover:bg-slate-700'
              }
              return (
                <button key={i} type="button" onClick={() => pick(i)} className={cls}>
                  <span className="font-bold mr-2">{String.fromCharCode(65 + i)}.</span>
                  {o}
                </button>
              )
            })}
          </div>

          {isPractice && chosenIdx !== undefined && (
            <div className={`mt-4 rounded-xl p-3 text-sm ${
              chosenIdx === q.answer ? 'bg-green-50 text-green-800 border border-green-200' : 'bg-amber-50 text-amber-900 border border-amber-200'
            }`}>
              <p className="font-semibold">
                {chosenIdx === q.answer ? 'Correct ✓' : `Correct answer: ${q.options[q.answer]}`}
              </p>
              {q.explanation && <p className="text-xs mt-1 opacity-80">Source: {q.explanation}</p>}
            </div>
          )}

          <div className="flex gap-3 mt-5">
            <button
              type="button"
              onClick={() => setMarked({ ...marked, [q.id]: !marked[q.id] })}
              className={`flex-1 border dark:border-slate-600 rounded-xl py-2.5 text-sm font-semibold ${
                marked[q.id] ? 'bg-purple-100 border-purple-400 text-purple-700' : 'text-navy dark:text-white'
              }`}
            >
              {marked[q.id] ? '★ Marked' : 'Mark for review'}
            </button>
            <button
              type="button"
              onClick={() => {
                if (isPractice && chosenIdx !== undefined) return
                setAnswers((a) => {
                  const c = { ...a }
                  delete c[q.id]
                  return c
                })
                setSkipped({ ...skipped, [q.id]: true })
              }}
              className="flex-1 border dark:border-slate-600 rounded-xl py-2.5 text-sm font-semibold text-gray-500"
            >
              Clear response
            </button>
          </div>

          <div className="flex gap-3 mt-3">
            <button
              type="button"
              disabled={current === 0}
              onClick={() => setCurrent(current - 1)}
              className="flex-1 bg-gray-100 dark:bg-slate-700 rounded-xl py-2.5 text-sm font-semibold disabled:opacity-40"
            >
              ← Previous
            </button>
            {current === test.questions.length - 1 ? (
              <button
                type="button"
                disabled={submitting}
                onClick={submit}
                className="flex-1 bg-navy text-white rounded-xl py-2.5 text-sm font-semibold"
              >
                Finish &amp; Submit ✓
              </button>
            ) : (
              <button
                type="button"
                onClick={() => setCurrent(current + 1)}
                className="flex-1 bg-navy text-white rounded-xl py-2.5 text-sm font-semibold"
              >
                Next →
              </button>
            )}
          </div>
        </div>

        {/* Palette */}
        <div className="lg:w-72 bg-white dark:bg-slate-800 rounded-2xl p-5 shadow-sm h-fit">
          <p className="text-xs font-bold tracking-widest text-gray-400 mb-3">QUESTION PALETTE</p>
          <div className="flex flex-wrap gap-2 mb-4">
            {test.questions.map((qq, i) => {
              const isAnswered = answers[qq.id] !== undefined
              const isSkipped = skipped[qq.id] && !isAnswered
              let cls = 'bg-gray-200 dark:bg-slate-700 text-gray-700 dark:text-slate-200'
              if (isAnswered) cls = 'bg-navy text-white'
              else if (marked[qq.id]) cls = 'bg-purple-500 text-white'
              else if (isSkipped) cls = 'bg-accent text-navy'
              return (
                <button
                  key={qq.id}
                  type="button"
                  onClick={() => setCurrent(i)}
                  className={`w-9 h-9 rounded-lg font-bold text-xs border-2 ${cls} ${
                    current === i ? 'border-black/50 dark:border-white' : 'border-transparent'
                  }`}
                >
                  {i + 1}
                </button>
              )
            })}
          </div>
          <div className="grid grid-cols-2 gap-2 text-xs text-gray-500 dark:text-slate-400 mb-4">
            <span className="flex items-center gap-1"><span className="w-3 h-3 bg-navy rounded" /> Answered</span>
            <span className="flex items-center gap-1"><span className="w-3 h-3 bg-accent rounded" /> Skipped</span>
            <span className="flex items-center gap-1"><span className="w-3 h-3 bg-purple-500 rounded" /> Marked</span>
            <span className="flex items-center gap-1"><span className="w-3 h-3 bg-gray-200 rounded" /> Not visited</span>
          </div>
          <div className="grid grid-cols-3 text-center border-t dark:border-slate-700 pt-3">
            <div><p className="text-xl font-extrabold text-navy dark:text-white">{answeredCount}</p><p className="text-xs text-gray-400">Answered</p></div>
            <div><p className="text-xl font-extrabold text-accent">{Object.values(skipped).filter(Boolean).length}</p><p className="text-xs text-gray-400">Skipped</p></div>
            <div><p className="text-xl font-extrabold text-purple-500">{Object.values(marked).filter(Boolean).length}</p><p className="text-xs text-gray-400">Marked</p></div>
          </div>
        </div>
      </div>
    </div>
  )
}
