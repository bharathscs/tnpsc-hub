import { useEffect, useState } from 'react'
import { useNavigate } from 'react-router-dom'
import { LineChart, Line, XAxis, YAxis, CartesianGrid, Tooltip, ResponsiveContainer, BarChart, Bar, Cell, ReferenceLine } from 'recharts'
import { api } from '../api'

export default function Progress() {
  const [data, setData] = useState(null)
  const [loading, setLoading] = useState(true)
  const navigate = useNavigate()

  useEffect(() => {
    api.getProgress()
      .then(setData)
      .catch(() => {})
      .finally(() => setLoading(false))
  }, [])

  if (loading) {
    return (
      <div className="bg-white dark:bg-slate-800 rounded-2xl p-6 text-center text-sm text-gray-500">
        Loading progress analytics...
      </div>
    )
  }

  const scoreTrend = data?.scoreTrend || []
  const subjectAccuracy = data?.subjectAccuracy || []
  const recentTests = data?.recentTests || []

  return (
    <div className="space-y-5">
      <div>
        <h1 className="text-2xl font-extrabold text-navy dark:text-white">Progress</h1>
        <p className="text-sm text-gray-500 dark:text-slate-400">Live score trends and subject accuracy from PostgreSQL</p>
      </div>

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

      {data?.testsAttended === 0 ? (
        <div className="bg-white dark:bg-slate-800 rounded-2xl p-6 text-center space-y-3 shadow-sm">
          <p className="font-bold text-navy dark:text-white">No test attempts recorded yet</p>
          <p className="text-sm text-gray-500 dark:text-slate-400">
            Finish one practice set or mock test to see your live score trend and subject accuracy charts.
          </p>
          <button
            type="button"
            onClick={() => navigate('/tests')}
            className="bg-navy text-white rounded-xl px-5 py-2.5 text-sm font-semibold"
          >
            Go to MCQ &amp; Tests →
          </button>
        </div>
      ) : (
        <>
          {/* Score trend */}
          <section className="bg-white dark:bg-slate-800 rounded-2xl p-5 shadow-sm">
            <p className="font-bold text-navy dark:text-white mb-3">Score trend</p>
            <div className="h-64">
              <ResponsiveContainer width="100%" height="100%">
                <LineChart data={scoreTrend}>
                  <CartesianGrid strokeDasharray="3 3" />
                  <XAxis dataKey="test" />
                  <YAxis domain={[0, 100]} />
                  <Tooltip />
                  <ReferenceLine y={60} stroke="#999" strokeDasharray="4 4" label="Target 60%" />
                  <Line type="monotone" dataKey="score" stroke="#16233f" strokeWidth={3} dot={{ fill: '#f5a623', r: 5 }} />
                </LineChart>
              </ResponsiveContainer>
            </div>
            <p className="text-xs text-gray-400 mt-2">● Score (%) · · · Target 60%</p>
          </section>

          {/* Accuracy by subject */}
          <section className="bg-white dark:bg-slate-800 rounded-2xl p-5 shadow-sm">
            <p className="font-bold text-navy dark:text-white mb-3">Accuracy by subject</p>
            <div className="h-64">
              <ResponsiveContainer width="100%" height="100%">
                <BarChart data={subjectAccuracy}>
                  <CartesianGrid strokeDasharray="3 3" />
                  <XAxis dataKey="subject" />
                  <YAxis domain={[0, 100]} />
                  <Tooltip />
                  <Bar dataKey="acc" radius={[6, 6, 0, 0]}>
                    {subjectAccuracy.map((s, i) => (
                      <Cell key={i} fill={s.acc < 60 ? '#f5a623' : '#16233f'} />
                    ))}
                  </Bar>
                </BarChart>
              </ResponsiveContainer>
            </div>
          </section>

          {/* Recent tests */}
          <section className="bg-white dark:bg-slate-800 rounded-2xl p-5 shadow-sm">
            <p className="font-bold text-navy dark:text-white mb-3">Recent tests</p>
            <div className="overflow-x-auto">
              <table className="w-full text-sm">
                <thead>
                  <tr className="text-left text-xs text-gray-400 border-b dark:border-slate-700">
                    <th className="py-2">Test</th><th>Date</th><th>Score</th><th>Accuracy</th><th>Time</th>
                  </tr>
                </thead>
                <tbody>
                  {recentTests.map((t, i) => (
                    <tr
                      key={t.attemptId || i}
                      onClick={() => t.attemptId && navigate(`/result?attempt=${encodeURIComponent(t.attemptId)}`)}
                      className="border-b dark:border-slate-700 last:border-0 hover:bg-gray-50 dark:hover:bg-slate-700/40 cursor-pointer"
                    >
                      <td className="py-2.5 font-medium text-navy dark:text-white">{t.name}</td>
                      <td>{t.date}</td>
                      <td className="font-semibold">{t.score}</td>
                      <td>{t.acc}</td>
                      <td>{t.time}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </section>
        </>
      )}
    </div>
  )
}
