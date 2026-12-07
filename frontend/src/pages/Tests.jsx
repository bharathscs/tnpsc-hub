import { useEffect, useState } from 'react'
import { useNavigate } from 'react-router-dom'
import { api } from '../api'

export default function Tests() {
  const [mode, setMode] = useState('practice')
  const [practiceSets, setPracticeSets] = useState([])
  const [mockTests, setMockTests] = useState([])
  const [loading, setLoading] = useState(true)
  const navigate = useNavigate()

  useEffect(() => {
    api.getTests()
      .then((res) => {
        setPracticeSets(res.practiceSets || [])
        setMockTests(res.mockTests || [])
      })
      .catch(() => {})
      .finally(() => setLoading(false))
  }, [])

  return (
    <div className="space-y-4">
      <div>
        <h1 className="text-2xl font-extrabold text-navy dark:text-white">MCQ &amp; Tests</h1>
        <p className="text-sm text-gray-500 dark:text-slate-400">Practise topic-wise from 582 real MCQs, then sit timed mocks</p>
      </div>

      {/* Mode toggle */}
      <div className="flex bg-white dark:bg-slate-800 rounded-xl p-1 border dark:border-slate-700 w-fit">
        <button
          type="button"
          onClick={() => setMode('practice')}
          className={`px-5 py-2 rounded-lg text-sm font-semibold transition ${
            mode === 'practice' ? 'bg-navy text-white' : 'text-gray-500 dark:text-slate-300'
          }`}
        >
          Practice Mode
        </button>
        <button
          type="button"
          onClick={() => setMode('mock')}
          className={`px-5 py-2 rounded-lg text-sm font-semibold transition ${
            mode === 'mock' ? 'bg-navy text-white' : 'text-gray-500 dark:text-slate-300'
          }`}
        >
          Mock Test Mode
        </button>
      </div>

      {loading ? (
        <div className="bg-white dark:bg-slate-800 rounded-2xl p-6 text-center text-sm text-gray-500">
          Loading tests from question bank...
        </div>
      ) : mode === 'practice' ? (
        <>
          <div className="bg-white dark:bg-slate-800 rounded-2xl p-4 flex items-center gap-3 text-sm text-gray-600 dark:text-slate-300 shadow-sm">
            <div className="w-10 h-10 rounded-xl bg-orange-100 flex items-center justify-center shrink-0">💡</div>
            Answer instantly with immediate feedback, or submit at the end to save stats to your profile.
          </div>
          <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-4">
            {practiceSets.map((p) => (
              <div key={p.id} className="bg-white dark:bg-slate-800 rounded-2xl p-5 shadow-sm flex flex-col">
                <span className="text-xs bg-gray-100 dark:bg-slate-700 text-gray-700 dark:text-slate-200 rounded-full px-3 py-1 w-fit">
                  {p.subtitle}
                </span>
                <p className="font-bold text-navy dark:text-white mt-3">{p.title}</p>
                <p className="text-sm text-gray-500 dark:text-slate-400 mb-4">
                  {p.questionCount} questions · {Math.ceil(p.durationSec / 60)} min
                </p>
                <button
                  type="button"
                  onClick={() => navigate(`/test/${encodeURIComponent(p.id)}`)}
                  className="mt-auto w-full bg-navy text-white rounded-xl py-2.5 text-sm font-semibold hover:bg-navydark"
                >
                  Start practice
                </button>
              </div>
            ))}
          </div>
        </>
      ) : (
        <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-4">
          {mockTests.map((m, i) => (
            <div
              key={m.id}
              className={`bg-white dark:bg-slate-800 rounded-2xl p-5 shadow-sm flex flex-col ${
                i === 0 ? 'border-2 border-navy/15' : ''
              }`}
            >
              <span className="text-xs bg-amber-100 text-amber-800 rounded-full px-3 py-1 font-semibold w-fit">
                {m.badge}
              </span>
              <p className="font-bold text-navy dark:text-white mt-3">{m.title}</p>
              <p className="text-xs text-gray-500 dark:text-slate-400 mt-1">{m.subtitle}</p>
              <p className="text-sm text-gray-500 dark:text-slate-400 mt-2 mb-4">
                {m.questionCount} questions · {Math.ceil(m.durationSec / 60)} min
              </p>
              <button
                type="button"
                onClick={() => navigate(`/test/${encodeURIComponent(m.id)}`)}
                className="mt-auto w-full bg-navy text-white rounded-xl py-2.5 text-sm font-semibold hover:bg-navydark"
              >
                Start test
              </button>
            </div>
          ))}
        </div>
      )}
    </div>
  )
}
