import { useState } from 'react'
import { api } from '../api'

const exams = ['Group 1', 'Group 2', 'Group 2A', 'Group 4', 'VAO']
const levels = ['Beginner', 'Intermediate', 'Advanced']
const times = ['30 min', '1 hr', '2 hrs', '3 hrs']
const languages = ['Tamil', 'English', 'Tanglish']

export default function Onboarding({ user, onComplete }) {
  const [step, setStep] = useState(1)
  const [name, setName] = useState(user?.name || '')
  const [exam, setExam] = useState(user?.exam || 'Group 2')
  const [level, setLevel] = useState(user?.level || 'Intermediate')
  const [time, setTime] = useState(
    times.includes(user?.dailyTime) ? user.dailyTime : '1 hr'
  )
  const [language, setLanguage] = useState(user?.language || 'Tamil')
  const [error, setError] = useState('')
  const [busy, setBusy] = useState(false)

  const finish = async () => {
    setError('')
    setBusy(true)
    try {
      const res = await api.updateProfile({
        name: name.trim() || user?.name || 'Aspirant',
        exam,
        level,
        dailyTime: time,
        language,
      })
      onComplete(res.user)
    } catch (err) {
      setError(err.message)
      setBusy(false)
    }
  }

  return (
    <div className="min-h-screen bg-cream flex items-center justify-center p-4">
      <div className="w-full max-w-md bg-white rounded-2xl shadow-sm p-6">
        <div className="flex justify-between items-center mb-4">
          <span className="text-xs font-bold text-gray-400">Step {step} of 2</span>
          <div className="flex gap-1">
            {[1, 2].map((s) => (
              <div
                key={s}
                className={`h-1.5 rounded-full w-10 ${s <= step ? 'bg-navy' : 'bg-gray-200'}`}
              />
            ))}
          </div>
        </div>

        {error && (
          <div role="alert" className="mb-4 bg-red-50 border border-red-200 text-red-700 rounded-xl px-4 py-2.5 text-sm">
            {error}
          </div>
        )}

        {step === 1 && (
          <div className="space-y-4">
            <h2 className="text-xl font-bold text-navy">About you</h2>
            <div>
              <label htmlFor="onbName" className="block text-sm font-semibold mb-1">What should we call you?</label>
              <input
                id="onbName"
                value={name}
                onChange={(e) => setName(e.target.value)}
                placeholder="Your name"
                className="w-full border rounded-xl px-4 py-3 text-base focus:outline-none focus:ring-2 ring-navy/30"
              />
            </div>

            <div>
              <label className="block text-sm font-semibold mb-1">Target exam</label>
              <div className="grid grid-cols-3 gap-2">
                {exams.map((ex) => (
                  <button
                    key={ex}
                    type="button"
                    onClick={() => setExam(ex)}
                    className={`border rounded-lg py-2 text-sm font-medium ${
                      exam === ex ? 'bg-navy text-white border-navy' : 'hover:bg-gray-50'
                    }`}
                  >
                    {ex}
                  </button>
                ))}
              </div>
            </div>

            <div>
              <label className="block text-sm font-semibold mb-1">Level</label>
              <div className="grid grid-cols-3 gap-2">
                {levels.map((l) => (
                  <button
                    key={l}
                    type="button"
                    onClick={() => setLevel(l)}
                    className={`border rounded-lg py-2 text-sm font-medium ${
                      level === l ? 'bg-navy text-white border-navy' : 'hover:bg-gray-50'
                    }`}
                  >
                    {l}
                  </button>
                ))}
              </div>
            </div>

            <div>
              <label className="block text-sm font-semibold mb-1">Daily study time</label>
              <div className="grid grid-cols-4 gap-2">
                {times.map((t) => (
                  <button
                    key={t}
                    type="button"
                    onClick={() => setTime(t)}
                    className={`border rounded-lg py-2 text-sm font-medium ${
                      time === t ? 'bg-navy text-white border-navy' : 'hover:bg-gray-50'
                    }`}
                  >
                    {t}
                  </button>
                ))}
              </div>
            </div>

            <div>
              <label className="block text-sm font-semibold mb-1">Preferred medium</label>
              <div className="grid grid-cols-3 gap-2">
                {languages.map((lang) => (
                  <button
                    key={lang}
                    type="button"
                    onClick={() => setLanguage(lang)}
                    className={`border rounded-lg py-2 text-sm font-medium ${
                      language === lang ? 'bg-navy text-white border-navy' : 'hover:bg-gray-50'
                    }`}
                  >
                    {lang}
                  </button>
                ))}
              </div>
            </div>

            <button
              type="button"
              onClick={() => {
                if (!name.trim()) return setError('Please enter your name')
                setError('')
                setStep(2)
              }}
              className="w-full bg-navy text-white rounded-xl py-3 font-semibold hover:bg-navydark"
            >
              Continue
            </button>
            <p className="text-xs text-gray-400 text-center">You can change all of this later in Profile</p>
          </div>
        )}

        {step === 2 && (
          <div className="space-y-4 text-center">
            <div className="text-5xl">🎯</div>
            <h2 className="text-xl font-bold text-navy">Vanakkam, {name || 'friend'}!</h2>
            <p className="text-sm text-gray-500">
              Your plan is set: <b>{exam}</b> · <b>{level}</b> · <b>{time}/day</b> · <b>{language}</b>
            </p>
            <button
              type="button"
              disabled={busy}
              onClick={finish}
              className="w-full bg-accent text-navy rounded-xl py-3 font-bold hover:brightness-95 disabled:opacity-50"
            >
              {busy ? 'Saving your study plan...' : 'Start learning →'}
            </button>
            <button type="button" onClick={() => setStep(1)} className="w-full text-sm text-gray-400">
              ← Back
            </button>
          </div>
        )}
      </div>
    </div>
  )
}
