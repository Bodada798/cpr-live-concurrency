'use strict'
const bridge = window.codexProxyPlugin
const el = id => document.getElementById(id)
const theme = () => document.documentElement.classList.toggle('dark',bridge?.theme === 'dark')
theme()
window.addEventListener('codex-proxy-themechange', theme)
function node(tag, text) {
  const item = document.createElement(tag)
  item.textContent = text
  return item
}
function metrics(data) {
  el('metrics').replaceChildren(...Object.entries(data).map(([name,value]) => {
    const box = node('article',name)
    box.append(node('b',value))
    return box
  }))
}
function table(data,empty) {
  const rows = data.map(values => {
    const row = document.createElement('tr')
    row.append(...values.map(value => node('td',value)))
    return row
  })
  if (!rows.length) {
    const cell = node('td',empty)
    cell.colSpan = 4
    const row = document.createElement('tr')
    row.append(cell)
    rows.push(row)
  }
  el('rows').replaceChildren(...rows)
}
let items = []
function render(data) {
  items = data.rows
  const missing = items.filter(a => a.used == null).length
  metrics({'账号总数':items.length, '占用中账号':items.filter(a => a.used > 0).length,
    '已知并发':items.reduce((sum,a) => sum + (a.used ?? 0),0), '占用未知':missing})
  list()
}
function list() {
  const shown = items.filter(a => !el('active').checked || a.used > 0)
  table(shown.map(a => [
    '#' + a.number + (a.enabled ? '' : ' · 停用'), a.provider,
    (a.used ?? '—') + ' / ' + (a.limit ?? '∞'),
    a.durations?.map(ms => (ms/1000).toFixed(1)).join(' · ') || '—'
  ]),'暂无符合条件的账号')
}
el('active').onchange = list
async function refresh() {
  if (el('refresh').disabled) return
  el('refresh').disabled = true
  try {
    const r = await bridge.request({method:'GET',path:'snapshot'})
    if (r.status !== 200) throw Error()
    render(JSON.parse(new TextDecoder().decode(r.body)))
    el('stamp').textContent = '更新于 ' + new Date().toLocaleTimeString()
    el('status').textContent = ''
  } catch {
    el('stamp').textContent = '更新失败'
    el('status').textContent = '数据可能已过期，请检查宿主连接和插件绑定。'
  } finally {
    el('refresh').disabled = false
  }
}
el('refresh').onclick = refresh
setInterval(() => { if (!document.hidden) refresh() }, 5000)
refresh()
