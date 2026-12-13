import { useEffect, useState } from 'react'
import { Routes, Route, NavLink, Navigate, useLocation, useNavigate } from 'react-router-dom'
import { api } from './api'
import Login from './pages/Login'
import Onboarding from './pages/Onboarding'
import Dashboard from './pages/Dashboard'
import Resources from './pages/Resources'
import ResourceViewer from './pages/ResourceViewer'
import Tests from './pages/Tests'
import TestRunner from './pages/TestRunner'
import TestResult from './pages/TestResult'
import BatchQs from './pages/BatchQs'
import DailyQuestions from './pages/DailyQuestions'
import Progress from './pages/Progress'
import Profile from './pages/Profile'

const menuItems = [
  { to: '/dashboard', label: 'Dashboard', icon: '🏠' },
  { to: '/resources', label: 'Resources', icon: '📚' },
  { to: '/tests', label: 'MCQ & Tests', icon: '❓' },
  { to: '/batch', label: 'Batch Repeated Qs', icon: '🔁' },
  { to: '/daily', label: 'Daily Questions', icon: '🧩' },
  { to: '/progress', label: 'Progress', icon: '📈' },
  { to: '/profile', label: 'Profile & Settings', icon: '⚙️' },
]

const bottomItems = [
  { to: '/dashboard', label: 'Home', icon: '🏠' },
  { to: '/resources', label: 'Books', icon: '📚' },
  { to: '/tests', label: 'Tests', icon: '❓' },
  { to: '/daily', label: 'Daily', icon: '🧩' },
  { to: '/progress', label: 'Progress', icon: '📈' },
]

export default function App() {
  const [drawerOpen, setDrawerOpen] = useState(false)
  const [user, setUser] = useState(null)
  const [streakDays, setStreakDays] = useState(0)
  const [booting, setBooting] = useState(true)
  const [authNotice, setAuthNotice] = useState('')
  const navigate = useNavigate()
  const location = useLocation()

  const applyTheme = (theme) => {
    document.documentElement.classList.toggle('dark', theme === 'dark')
  }

  const refreshStreak = async () => {
    try {
      const dash = await api.getDashboard()
      setStreakDays(dash.streakDays || 0)
    } catch {
      // ignore if offline
    }
  }

  useEffect(() => {
    let active = true
    const boot = async () => {
      const params = new URLSearchParams(location.search)
      const authResult = params.get('auth')
      const authErr = params.get('auth_error')
      if (authResult || authErr) {
        window.history.replaceState({}, '', location.pathname)
      }
      if (authErr) {
        if (active) {
          setAuthNotice(authErr)
          setBooting(false)
        }
        return
      }

      try {
        const cfg = await api.getAuthConfig()
        if (!cfg.authenticated) {
          if (active) {
            setUser(null)
            applyTheme('light')
            setBooting(false)
          }
          return
        }
        const me = await api.getMe()
        if (!active) return
        setUser(me.user)
        applyTheme(me.user?.theme)
        await refreshStreak()
        if (authResult === 'google_signup') {
          navigate('/onboarding', { replace: true })
        } else if (location.pathname === '/' || authResult === 'google_login') {
          navigate('/dashboard', { replace: true })
        }
      } catch {
        if (active) setUser(null)
      } finally {
        if (active) setBooting(false)
      }
    }
    boot()
    return () => { active = false }
  }, [])

  const handleUserChange = (nextUser) => {
    setUser(nextUser)
    applyTheme(nextUser?.theme)
  }

  const logout = async () => {
    try {
      await api.logout()
    } catch {
      // ignore network issue on logout
    }
    setUser(null)
    setStreakDays(0)
    applyTheme('light')
    setDrawerOpen(false)
    navigate('/')
  }

  if (booting) {
    return (
      <div className="min-h-screen bg-cream flex flex-col items-center justify-center p-4">
        <div className="text-3xl font-extrabold text-navy">
          TNPSC<span className="text-accent">HUB</span>
        </div>
        <p className="text-sm text-gray-500 mt-2">Loading your study desk...</p>
      </div>
    )
  }

  return (
    <Routes>
      <Route
        path="/"
        element={
          user
            ? <Navigate to="/dashboard" replace />
            : <Login initialError={authNotice} onAuthenticated={(u, isNew) => {
                handleUserChange(u)
                refreshStreak()
                navigate(isNew ? '/onboarding' : '/dashboard')
              }} />
        }
      />
      <Route
        path="/onboarding"
        element={
          user
            ? <Onboarding user={user} onComplete={(updated) => {
                handleUserChange(updated)
                refreshStreak()
                navigate('/dashboard')
              }} />
            : <Navigate to="/" replace />
        }
      />
      <Route
        path="/*"
        element={
          !user ? (
            <Navigate to="/" replace />
          ) : (
            <div className="min-h-screen bg-cream dark:bg-slate-900 overflow-x-hidden">
              {/* Top bar */}
              <header className="sticky top-0 z-40 bg-navy text-white flex items-center justify-between px-4 py-3 shadow">
                <div className="flex items-center gap-3">
                  <button
                    type="button"
                    aria-label="Open menu"
                    onClick={() => setDrawerOpen(true)}
                    className="text-2xl md:hidden min-w-[36px] min-h-[36px] flex items-center justify-center"
                  >
                    ☰
                  </button>
                  <button
                    type="button"
                    onClick={() => navigate('/dashboard')}
                    className="font-extrabold text-lg tracking-wide text-left"
                  >
                    TNPSC<span className="text-accent">HUB</span>
                  </button>
                </div>
                <div className="flex items-center gap-2">
                  <span className="text-sm bg-white/10 rounded-full px-3 py-1 whitespace-nowrap">
                    🔥 {streakDays} {streakDays === 1 ? 'day' : 'days'} streak
                  </span>
                </div>
              </header>

              <div className="flex">
                {/* Desktop sidebar */}
                <aside className="hidden md:flex md:flex-col justify-between w-60 shrink-0 bg-white dark:bg-slate-800 border-r dark:border-slate-700 md:sticky md:top-[52px] md:h-[calc(100vh-52px)] overflow-y-auto p-4">
                  <div>
                    <p className="text-xs text-gray-400 font-bold mb-3 px-1">MENU</p>
                    <nav className="space-y-1">
                      {menuItems.map((m) => (
                        <NavLink
                          key={m.to}
                          to={m.to}
                          className={({ isActive }) =>
                            `flex items-center gap-3 px-3 py-2.5 rounded-lg text-sm font-medium transition ${
                              isActive
                                ? 'bg-navy text-white'
                                : 'text-gray-600 dark:text-slate-300 hover:bg-gray-100 dark:hover:bg-slate-700'
                            }`
                          }
                        >
                          <span>{m.icon}</span>{m.label}
                        </NavLink>
                      ))}
                    </nav>
                  </div>

                  <div className="mt-6 pt-4 border-t dark:border-slate-700 space-y-3">
                    <div className="flex items-center gap-2.5 text-sm">
                      <div className="w-9 h-9 rounded-full bg-navy text-accent font-bold flex items-center justify-center shrink-0">
                        {(user.name?.[0] || 'T').toUpperCase()}
                      </div>
                      <div className="min-w-0">
                        <p className="font-semibold text-navy dark:text-white text-xs truncate">{user.name}</p>
                        <p className="text-gray-500 dark:text-slate-400 text-[11px] truncate">
                          {user.exam} · {user.level || 'Intermediate'}
                        </p>
                      </div>
                    </div>
                    <button
                      type="button"
                      onClick={logout}
                      className="w-full text-left px-3 py-2 text-xs text-red-600 dark:text-red-400 font-semibold hover:bg-red-50 dark:hover:bg-red-950/30 rounded-lg"
                    >
                      🚪 Log out
                    </button>
                  </div>
                </aside>

                {/* Mobile drawer */}
                {drawerOpen && (
                  <>
                    <div className="fixed inset-0 bg-black/40 z-40" onClick={() => setDrawerOpen(false)} />
                    <aside className="fixed left-0 top-0 bottom-0 w-64 bg-white dark:bg-slate-800 z-50 p-4 shadow-xl flex flex-col justify-between">
                      <div>
                        <div className="flex justify-between items-center mb-4">
                          <span className="font-extrabold text-navy dark:text-white">
                            TNPSC<span className="text-accent">HUB</span>
                          </span>
                          <button type="button" aria-label="Close menu" onClick={() => setDrawerOpen(false)} className="text-xl px-2">
                            ✕
                          </button>
                        </div>
                        <p className="text-xs text-gray-400 font-bold mb-3">MENU</p>
                        <nav className="space-y-1">
                          {menuItems.map((m) => (
                            <NavLink
                              key={m.to}
                              to={m.to}
                              onClick={() => setDrawerOpen(false)}
                              className={({ isActive }) =>
                                `flex items-center gap-3 px-3 py-3 rounded-lg text-sm font-medium ${
                                  isActive
                                    ? 'bg-navy text-white'
                                    : 'text-gray-600 dark:text-slate-300 hover:bg-gray-100 dark:hover:bg-slate-700'
                                }`
                              }
                            >
                              <span>{m.icon}</span>{m.label}
                            </NavLink>
                          ))}
                        </nav>
                      </div>
                      <button
                        type="button"
                        onClick={logout}
                        className="mt-6 w-full text-left px-3 py-3 text-sm text-red-500 font-medium hover:bg-red-50 rounded-lg"
                      >
                        🚪 Log out
                      </button>
                    </aside>
                  </>
                )}

                {/* Main content */}
                <main className="flex-1 min-w-0 pb-24 md:pb-6 px-4 py-4 max-w-6xl mx-auto w-full">
                  <Routes>
                    <Route path="dashboard" element={<Dashboard user={user} onStreakSync={refreshStreak} />} />
                    <Route path="resources" element={<Resources />} />
                    <Route path="resources/view/:id" element={<ResourceViewer />} />
                    <Route path="tests" element={<Tests />} />
                    <Route path="test/:id" element={<TestRunner onSubmitted={refreshStreak} />} />
                    <Route path="result" element={<TestResult />} />
                    <Route path="batch" element={<BatchQs />} />
                    <Route path="daily" element={<DailyQuestions onStreakSync={refreshStreak} />} />
                    <Route path="progress" element={<Progress />} />
                    <Route path="profile" element={<Profile user={user} onUserChange={handleUserChange} onLogout={logout} />} />
                    <Route path="*" element={<Navigate to="/dashboard" replace />} />
                  </Routes>
                </main>
              </div>

              {/* Mobile bottom nav */}
              <nav className="md:hidden fixed bottom-0 left-0 right-0 bg-white dark:bg-slate-800 border-t dark:border-slate-700 flex justify-around py-2 z-40">
                {bottomItems.map((b) => (
                  <NavLink
                    key={b.to}
                    to={b.to}
                    className={({ isActive }) =>
                      `flex flex-col items-center text-[11px] px-2 py-1 ${
                        isActive ? 'text-navy dark:text-accent font-bold' : 'text-gray-400'
                      }`
                    }
                  >
                    <span className="text-lg leading-none mb-0.5">{b.icon}</span>{b.label}
                  </NavLink>
                ))}
              </nav>
            </div>
          )
        }
      />
    </Routes>
  )
}
