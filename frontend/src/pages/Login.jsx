import { useEffect, useState } from 'react'
import { api } from '../api'

export default function Login({ initialError = '', onAuthenticated }) {
  const [mode, setMode] = useState('signup') // signup | login
  const [step, setStep] = useState('form') // form | otp
  const [name, setName] = useState('')
  const [email, setEmail] = useState('')
  const [password, setPassword] = useState('')
  const [otp, setOtp] = useState('')
  const [error, setError] = useState(initialError)
  const [busy, setBusy] = useState(false)
  const [authCfg, setAuthCfg] = useState({ googleEnabled: false, emailOtpEnabled: true, loaded: false })

  useEffect(() => {
    api.getAuthConfig()
      .then((cfg) => setAuthCfg({ ...cfg, loaded: true }))
      .catch(() => setAuthCfg({ googleEnabled: false, emailOtpEnabled: true, loaded: true }))
  }, [])

  useEffect(() => {
    if (initialError) setError(initialError)
  }, [initialError])

  const sendOtp = async (e) => {
    e.preventDefault()
    setError('')
    if (!name.trim()) return setError('Please enter your full name')
    if (!email.trim()) return setError('Please enter your email address')
    if (password.length < 8) return setError('Password must be at least 8 characters')
    setBusy(true)
    try {
      await api.requestOtp({ name: name.trim(), email: email.trim(), password })
      setStep('otp')
    } catch (err) {
      setError(err.message)
    } finally {
      setBusy(false)
    }
  }

  const verifyOtp = async (e) => {
    e.preventDefault()
    setError('')
    if (otp.trim().length !== 6) return setError('Please enter the 6-digit verification code')
    setBusy(true)
    try {
      const res = await api.verifyOtp({ email: email.trim(), otp: otp.trim() })
      onAuthenticated(res.user, true)
    } catch (err) {
      setError(err.message)
    } finally {
      setBusy(false)
    }
  }

  const submitLogin = async (e) => {
    e.preventDefault()
    setError('')
    if (!email.trim() || !password) return setError('Please enter your email and password')
    setBusy(true)
    try {
      const res = await api.login({ email: email.trim(), password })
      onAuthenticated(res.user, false)
    } catch (err) {
      setError(err.message)
    } finally {
      setBusy(false)
    }
  }

  const otpDisabled = mode === 'signup' && authCfg.loaded && !authCfg.emailOtpEnabled

  return (
    <div className="min-h-screen bg-cream flex items-center justify-center p-4">
      <div className="w-full max-w-md">
        <div className="text-center mb-6">
          <h1 className="text-3xl font-extrabold text-navy">
            TNPSC<span className="text-accent">HUB</span>
          </h1>
          <p className="text-gray-500 mt-1 text-sm">Learn, practise and crack TNPSC. வரவேற்கிறோம்</p>
        </div>

        {step === 'form' ? (
          <div className="bg-white rounded-2xl shadow-sm p-6 space-y-4">
            {/* Mode Switch */}
            <div className="flex bg-cream rounded-xl p-1">
              <button
                type="button"
                onClick={() => { setMode('signup'); setError('') }}
                className={`flex-1 py-2 rounded-lg text-sm font-semibold transition ${
                  mode === 'signup' ? 'bg-navy text-white' : 'text-gray-600'
                }`}
              >
                Create account
              </button>
              <button
                type="button"
                onClick={() => { setMode('login'); setError('') }}
                className={`flex-1 py-2 rounded-lg text-sm font-semibold transition ${
                  mode === 'login' ? 'bg-navy text-white' : 'text-gray-600'
                }`}
              >
                Log in
              </button>
            </div>

            {authCfg.googleEnabled && (
              <>
                <a
                  href="/api/auth/google"
                  className="w-full border rounded-xl py-3 font-medium hover:bg-gray-50 flex items-center justify-center gap-2 text-navy"
                >
                  <span className="text-red-500 font-bold">G</span> Continue with Google
                </a>
                <div className="flex items-center gap-4 text-gray-400 text-xs">
                  <div className="flex-1 h-px bg-gray-200" />OR<div className="flex-1 h-px bg-gray-200" />
                </div>
              </>
            )}

            {error && (
              <div role="alert" className="bg-red-50 border border-red-200 text-red-700 rounded-xl px-4 py-2.5 text-sm font-medium">
                {error}
              </div>
            )}

            {otpDisabled && (
              <div className="bg-amber-50 border border-amber-200 text-amber-800 rounded-xl px-4 py-2.5 text-sm">
                {authCfg.googleEnabled
                  ? 'Email OTP is temporarily unavailable. Please use Continue with Google.'
                  : 'Email OTP registration is temporarily unavailable.'}
              </div>
            )}

            <form onSubmit={mode === 'signup' ? sendOtp : submitLogin} className="space-y-4" noValidate>
              {mode === 'signup' && (
                <div>
                  <label htmlFor="authName" className="block text-sm font-semibold text-navy mb-1">Full name</label>
                  <input
                    id="authName"
                    value={name}
                    onChange={(e) => setName(e.target.value)}
                    placeholder="e.g. Karthik Raja"
                    className="w-full border rounded-xl px-4 py-3 text-base focus:outline-none focus:ring-2 ring-navy/30"
                  />
                </div>
              )}

              <div>
                <label htmlFor="authEmail" className="block text-sm font-semibold text-navy mb-1">Email</label>
                <input
                  id="authEmail"
                  type="email"
                  value={email}
                  onChange={(e) => setEmail(e.target.value)}
                  placeholder="you@gmail.com"
                  className="w-full border rounded-xl px-4 py-3 text-base focus:outline-none focus:ring-2 ring-navy/30"
                />
              </div>

              <div>
                <label htmlFor="authPassword" className="block text-sm font-semibold text-navy mb-1">
                  {mode === 'signup' ? 'Password (min 8 characters)' : 'Password'}
                </label>
                <input
                  id="authPassword"
                  type="password"
                  value={password}
                  onChange={(e) => setPassword(e.target.value)}
                  placeholder="Enter password"
                  className="w-full border rounded-xl px-4 py-3 text-base focus:outline-none focus:ring-2 ring-navy/30"
                />
              </div>

              <button
                type="submit"
                disabled={busy || otpDisabled}
                className="w-full bg-navy text-white rounded-xl py-3 font-semibold hover:bg-navydark disabled:opacity-50"
              >
                {busy
                  ? 'Please wait...'
                  : mode === 'signup'
                    ? 'Send OTP ✈'
                    : 'Log in →'}
              </button>
            </form>

            <p className="text-xs text-center text-gray-400">
              Free TNPSC preparation · Tamil &amp; English Samacheer books included
            </p>
          </div>
        ) : (
          <form onSubmit={verifyOtp} className="bg-white rounded-2xl shadow-sm p-6 space-y-4">
            <h2 className="font-bold text-navy text-lg">Enter 6-digit OTP</h2>
            <p className="text-sm text-gray-500">Verification code sent to <b>{email}</b></p>
            {error && (
              <div role="alert" className="bg-red-50 border border-red-200 text-red-700 rounded-xl px-4 py-2.5 text-sm font-medium">
                {error}
              </div>
            )}
            <input
              id="authOtp"
              value={otp}
              inputMode="numeric"
              onChange={(e) => setOtp(e.target.value.replace(/\D/g, ''))}
              placeholder="000000"
              maxLength={6}
              className="w-full border rounded-xl px-4 py-3 text-center text-2xl tracking-[0.4em] focus:outline-none focus:ring-2 ring-navy/30"
            />
            <button
              type="submit"
              disabled={busy}
              className="w-full bg-navy text-white rounded-xl py-3 font-semibold hover:bg-navydark disabled:opacity-50"
            >
              {busy ? 'Verifying...' : 'Verify & Continue'}
            </button>
            <button
              type="button"
              onClick={() => { setStep('form'); setError('') }}
              className="w-full text-sm text-gray-500 hover:text-navy"
            >
              ← Back
            </button>
          </form>
        )}

        <p className="text-center text-xs text-gray-400 mt-6">Made for Tamil Nadu government exam aspirants</p>
      </div>
    </div>
  )
}
