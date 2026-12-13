import { useEffect, useRef, useState } from 'react'
import { useNavigate, useParams } from 'react-router-dom'
import * as pdfjsLib from 'pdfjs-dist'
import workerUrl from 'pdfjs-dist/build/pdf.worker.min.mjs?url'
import { api } from '../api'

pdfjsLib.GlobalWorkerOptions.workerSrc = workerUrl

class DriveRangeTransport extends pdfjsLib.PDFDataRangeTransport {
  constructor(length, url, onFailure) {
    super(length, null)
    this.url = url
    this.onFailure = onFailure
    this.controllers = new Set()
  }

  requestDataRange(begin, end) {
    const controller = new AbortController()
    this.controllers.add(controller)
    fetch(this.url, {
      credentials: 'same-origin',
      headers: { Range: `bytes=${begin}-${end - 1}` },
      signal: controller.signal,
    })
      .then(async (res) => {
        if (!res.ok) throw new Error(`Failed loading book chunk (${res.status})`)
        const buf = await res.arrayBuffer()
        this.onDataRange(begin, new Uint8Array(buf))
      })
      .catch((err) => {
        if (err?.name !== 'AbortError' && this.onFailure) {
          this.onFailure(err)
        }
      })
      .finally(() => this.controllers.delete(controller))
  }

  abort() {
    for (const c of this.controllers) c.abort()
    this.controllers.clear()
  }
}

export default function ResourceViewer() {
  const { id } = useParams()
  const navigate = useNavigate()
  const [item, setItem] = useState(null)
  const [loadingMeta, setLoadingMeta] = useState(true)
  const [error, setError] = useState('')

  // PDF state
  const [pdfDoc, setPdfDoc] = useState(null)
  const [numPages, setNumPages] = useState(0)
  const [pageNum, setPageNum] = useState(1)
  const [pageInput, setPageInput] = useState('1')
  const [zoom, setZoom] = useState(1.0)
  const [loadingContent, setLoadingContent] = useState(true)
  const [renderingPage, setRenderingPage] = useState(false)

  // Text / Markdown / JSON state
  const [textContent, setTextContent] = useState('')

  const containerRef = useRef(null)
  const canvasRef = useRef(null)
  const renderTaskRef = useRef(null)

  const pageStorageKey = `tnpschub_book_page_${id}`

  useEffect(() => {
    let cancelled = false
    setLoadingMeta(true)
    setLoadingContent(true)
    setError('')
    setPdfDoc(null)
    setTextContent('')

    api.getResource(id)
      .then((res) => {
        if (cancelled) return
        setItem(res.item)
      })
      .catch((err) => {
        if (!cancelled) setError(err.message || 'Could not load book info')
      })
      .finally(() => {
        if (!cancelled) setLoadingMeta(false)
      })

    return () => { cancelled = true }
  }, [id])

  const isPdf = item && (
    item.mimeType === 'application/pdf' ||
    item.mimeType === 'application/vnd.google-apps.document'
  )

  // Load PDF or Text content inside our page
  useEffect(() => {
    if (!item) return
    let cancelled = false
    let loadedTask = null

    const contentUrl = `/api/resources/${encodeURIComponent(item.id)}/content`

    if (isPdf) {
      setLoadingContent(true)
      const hasKnownSize = item.mimeType === 'application/pdf' && Number(item.sizeBytes) > 0
      const docOpts = hasKnownSize
        ? {
            length: Number(item.sizeBytes),
            range: new DriveRangeTransport(Number(item.sizeBytes), contentUrl, (err) => {
              if (!cancelled) {
                setError(err?.message || 'Unable to stream PDF chunks inside reader.')
                setLoadingContent(false)
              }
            }),
            rangeChunkSize: 65536,
            disableAutoFetch: true,
            disableStream: true,
          }
        : {
            url: contentUrl,
            withCredentials: true,
            rangeChunkSize: 65536,
            disableAutoFetch: false,
            disableStream: false,
          }
      loadedTask = pdfjsLib.getDocument(docOpts)

      loadedTask.promise
        .then((doc) => {
          if (cancelled) {
            doc.destroy()
            return
          }
          const savedPage = Number(localStorage.getItem(pageStorageKey) || '1')
          const startPage = savedPage >= 1 && savedPage <= doc.numPages ? savedPage : 1
          setPdfDoc(doc)
          setNumPages(doc.numPages)
          setPageNum(startPage)
          setPageInput(String(startPage))
          setLoadingContent(false)
        })
        .catch((err) => {
          if (!cancelled) {
            setError(err?.message || 'Unable to load PDF inside reader.')
            setLoadingContent(false)
          }
        })
    } else {
      setLoadingContent(true)
      fetch(contentUrl, { credentials: 'same-origin' })
        .then(async (res) => {
          if (!res.ok) {
            let msg = `Failed to load document (${res.status})`
            try {
              const j = await res.json()
              if (j.error) msg = j.error
            } catch {
              // ignore non-json error body
            }
            throw new Error(msg)
          }
          return res.text()
        })
        .then((txt) => {
          if (cancelled) return
          if (item.mimeType === 'application/json') {
            try {
              setTextContent(JSON.stringify(JSON.parse(txt), null, 2))
            } catch {
              setTextContent(txt)
            }
          } else {
            setTextContent(txt)
          }
          setLoadingContent(false)
        })
        .catch((err) => {
          if (!cancelled) {
            setError(err.message || 'Unable to load study file')
            setLoadingContent(false)
          }
        })
    }

    return () => {
      cancelled = true
      if (loadedTask) loadedTask.destroy().catch(() => {})
    }
  }, [item, isPdf, pageStorageKey])

  // Render active PDF page onto canvas
  useEffect(() => {
    if (!pdfDoc || !canvasRef.current || !containerRef.current) return
    let cancelled = false

    const renderPage = async () => {
      setRenderingPage(true)
      try {
        if (renderTaskRef.current) {
          try { renderTaskRef.current.cancel() } catch { /* ignore */ }
        }
        const page = await pdfDoc.getPage(pageNum)
        if (cancelled || !canvasRef.current || !containerRef.current) return

        const baseVp = page.getViewport({ scale: 1 })
        const availWidth = Math.max(280, containerRef.current.clientWidth - 24)
        const fitScale = (availWidth / baseVp.width) * zoom
        const dpr = Math.min(window.devicePixelRatio || 1, 2)
        const viewport = page.getViewport({ scale: fitScale })

        const canvas = canvasRef.current
        const ctx = canvas.getContext('2d')
        canvas.width = Math.floor(viewport.width * dpr)
        canvas.height = Math.floor(viewport.height * dpr)
        canvas.style.width = `${Math.floor(viewport.width)}px`
        canvas.style.height = `${Math.floor(viewport.height)}px`

        ctx.setTransform(dpr, 0, 0, dpr, 0, 0)
        const task = page.render({ canvasContext: ctx, viewport })
        renderTaskRef.current = task
        await task.promise
        localStorage.setItem(pageStorageKey, String(pageNum))
      } catch (err) {
        if (!cancelled && err?.name !== 'RenderingCancelledException') {
          setError('Could not render this page. Try Prev/Next or reload.')
        }
      } finally {
        if (!cancelled) setRenderingPage(false)
      }
    }

    renderPage()
    const onResize = () => renderPage()
    window.addEventListener('resize', onResize)
    return () => {
      cancelled = true
      window.removeEventListener('resize', onResize)
      if (renderTaskRef.current) {
        try { renderTaskRef.current.cancel() } catch { /* ignore */ }
      }
    }
  }, [pdfDoc, pageNum, zoom, pageStorageKey])

  const goToPage = (target) => {
    const clamped = Math.max(1, Math.min(numPages || 1, target))
    setPageNum(clamped)
    setPageInput(String(clamped))
  }

  const jumpFromInput = (e) => {
    e.preventDefault()
    const n = Number(pageInput)
    if (Number.isFinite(n) && n >= 1) goToPage(Math.floor(n))
  }

  const toggleStatus = async (patch) => {
    if (!item) return
    const nextCompleted = patch.completed !== undefined ? patch.completed : item.completed
    const nextSaved = patch.saved !== undefined ? patch.saved : item.saved
    const prev = item
    setItem({ ...item, completed: nextCompleted, saved: nextSaved })
    try {
      await api.updateResourceStatus(item.id, { completed: nextCompleted, saved: nextSaved })
    } catch {
      setItem(prev)
    }
  }

  const backToClass = () => {
    if (item?.stdLevel && item.stdLevel !== 'General') {
      navigate(`/resources?class=${encodeURIComponent(item.stdLevel)}`)
    } else {
      navigate('/resources')
    }
  }

  if (loadingMeta) {
    return (
      <div className="bg-white dark:bg-slate-800 rounded-2xl p-6 text-center text-sm text-gray-500">
        Opening book reader...
      </div>
    )
  }

  if (!item) {
    return (
      <div className="bg-white dark:bg-slate-800 rounded-2xl p-6 text-center space-y-3">
        <p className="font-bold text-red-600">{error || 'Book not found'}</p>
        <button
          type="button"
          onClick={() => navigate('/resources')}
          className="bg-navy text-white rounded-xl px-4 py-2 text-sm font-semibold"
        >
          ← Back to Books
        </button>
      </div>
    )
  }

  return (
    <div className="space-y-4">
      {/* Header Bar */}
      <div className="bg-white dark:bg-slate-800 rounded-2xl p-4 shadow-sm flex flex-wrap items-center justify-between gap-3">
        <div className="flex items-center gap-3 min-w-0">
          <button
            type="button"
            onClick={backToClass}
            className="border dark:border-slate-700 rounded-xl px-3.5 py-2 text-xs sm:text-sm font-semibold text-navy dark:text-white hover:bg-gray-50 shrink-0"
          >
            ← Back
          </button>
          <div className="min-w-0">
            <h1 className="font-extrabold text-navy dark:text-white text-sm sm:text-base truncate">
              {item.title}
            </h1>
            <p className="text-xs text-gray-500 dark:text-slate-400">
              {item.stdLevel} · {item.medium} · {item.sizeLabel}
            </p>
          </div>
        </div>

        <div className="flex items-center gap-2 flex-wrap">
          <label className="flex items-center gap-1.5 text-xs font-medium text-gray-700 dark:text-slate-200 border dark:border-slate-700 rounded-xl px-3 py-2 cursor-pointer">
            <input
              type="checkbox"
              checked={!!item.completed}
              onChange={() => toggleStatus({ completed: !item.completed })}
            />
            Done
          </label>
          <button
            type="button"
            onClick={() => toggleStatus({ saved: !item.saved })}
            className={`text-xs px-3 py-2 rounded-xl border dark:border-slate-700 font-semibold ${
              item.saved ? 'bg-amber-100 border-amber-300 text-amber-800' : 'text-gray-600 dark:text-slate-300'
            }`}
          >
            {item.saved ? '🔖 Saved' : 'Save'}
          </button>
          <a
            href={`/api/resources/${encodeURIComponent(item.id)}/content?download=1`}
            className="bg-navy text-white rounded-xl px-3.5 py-2 text-xs font-semibold hover:bg-navydark"
          >
            Download ↓
          </a>
        </div>
      </div>

      {error && (
        <div role="alert" className="bg-red-50 border border-red-200 text-red-700 rounded-2xl p-4 text-sm font-medium">
          {error}
        </div>
      )}

      {isPdf ? (
        <div className="space-y-3">
          {/* PDF Controls */}
          <div className="bg-navy text-white rounded-2xl px-4 py-2.5 flex flex-wrap items-center justify-between gap-3">
            <div className="flex items-center gap-2">
              <button
                type="button"
                disabled={!pdfDoc || pageNum <= 1}
                onClick={() => goToPage(pageNum - 1)}
                className="bg-white/15 hover:bg-white/25 disabled:opacity-40 rounded-lg px-3 py-1.5 text-xs font-bold"
              >
                ← Prev
              </button>
              <form onSubmit={jumpFromInput} className="flex items-center gap-1.5 text-xs">
                <span>Page</span>
                <input
                  aria-label="Page number"
                  value={pageInput}
                  onChange={(e) => setPageInput(e.target.value.replace(/\D/g, ''))}
                  className="w-12 text-center bg-white text-navy font-bold rounded-md py-1"
                />
                <span>of {numPages || '—'}</span>
              </form>
              <button
                type="button"
                disabled={!pdfDoc || pageNum >= numPages}
                onClick={() => goToPage(pageNum + 1)}
                className="bg-white/15 hover:bg-white/25 disabled:opacity-40 rounded-lg px-3 py-1.5 text-xs font-bold"
              >
                Next →
              </button>
            </div>

            <div className="flex items-center gap-1.5">
              <button
                type="button"
                disabled={!pdfDoc || zoom <= 0.7}
                onClick={() => setZoom((z) => Math.max(0.7, Number((z - 0.2).toFixed(2))))}
                className="bg-white/15 hover:bg-white/25 disabled:opacity-40 rounded-lg px-2.5 py-1 text-xs font-bold"
              >
                −
              </button>
              <span className="text-xs font-semibold w-12 text-center">{Math.round(zoom * 100)}%</span>
              <button
                type="button"
                disabled={!pdfDoc || zoom >= 2.2}
                onClick={() => setZoom((z) => Math.min(2.2, Number((z + 0.2).toFixed(2))))}
                className="bg-white/15 hover:bg-white/25 disabled:opacity-40 rounded-lg px-2.5 py-1 text-xs font-bold"
              >
                +
              </button>
            </div>
          </div>

          {/* Canvas Book Viewport */}
          <div
            ref={containerRef}
            className="bg-gray-200/70 dark:bg-slate-900 rounded-2xl p-3 flex flex-col items-center justify-center min-h-[480px] overflow-x-auto"
          >
            {loadingContent ? (
              <div className="text-center py-16 space-y-2">
                <p className="font-bold text-navy dark:text-white text-sm">Loading book pages inside TNPSCHUB...</p>
                <p className="text-xs text-gray-500">Large textbooks stream page-by-page without leaving this page.</p>
              </div>
            ) : (
              <div className="relative">
                {renderingPage && (
                  <div className="text-xs font-semibold text-navy bg-amber-100 rounded-full px-3 py-1 mb-2 text-center">
                    Rendering page {pageNum}...
                  </div>
                )}
                <canvas ref={canvasRef} className="shadow-md rounded-lg bg-white mx-auto block" />
              </div>
            )}
          </div>

          {numPages > 1 && (
            <div className="flex justify-between items-center gap-3">
              <button
                type="button"
                disabled={pageNum <= 1}
                onClick={() => { goToPage(pageNum - 1); window.scrollTo({ top: 0 }) }}
                className="flex-1 bg-white dark:bg-slate-800 border dark:border-slate-700 rounded-xl py-2.5 text-sm font-semibold text-navy dark:text-white disabled:opacity-40"
              >
                ← Previous Page
              </button>
              <button
                type="button"
                disabled={pageNum >= numPages}
                onClick={() => { goToPage(pageNum + 1); window.scrollTo({ top: 0 }) }}
                className="flex-1 bg-navy text-white rounded-xl py-2.5 text-sm font-semibold disabled:opacity-40"
              >
                Next Page →
              </button>
            </div>
          )}
        </div>
      ) : (
        <div className="bg-white dark:bg-slate-800 rounded-2xl p-5 shadow-sm">
          {loadingContent ? (
            <p className="text-sm text-gray-500 text-center py-8">Loading notes content...</p>
          ) : (
            <pre className="whitespace-pre-wrap break-words text-sm text-navy dark:text-slate-100 leading-relaxed font-sans">
              {textContent}
            </pre>
          )}
        </div>
      )}
    </div>
  )
}
