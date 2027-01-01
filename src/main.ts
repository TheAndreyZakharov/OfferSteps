import { t, language, setLanguage } from './locale'
import { isDemo, demoBadge, demoWelcome, exportLabel } from './demo'
import {draftRecovery,clearDrafts} from './drafts'
import {statusCatalog} from './status-catalog'
import {recordHistory} from './record-history'
import {insights} from './insights'
import {transfer,configureCardExport,refreshTransferRoles} from './transfer'
import {noteEditor} from './markdown'
import { reminders } from './reminders'
import { timeline } from './timeline'
import { offers } from './offers'
import { companies } from './companies'
import { board } from './board'
import { applicationTable,type Summary } from './table'
import { dashboard } from './dashboard'
import { funnel } from './funnel'
import { backups } from './backups'
import { calendar } from './calendar'
import { stageEditor } from './stages'
import { detailsEditor, type Details } from './details'
import { analytics } from './analytics'
import { invoke } from '@tauri-apps/api/core'
import logo from '../assets/offersteps.svg'
import { destinations, groups, icon, navigation } from './workspace'
import {clearDrill,drillScope,effectiveScope,matchesScope,scopeKey,initScopes,refreshCatalog,resetScopes,scopedPage,setDrill,setPageScope,tr} from './resume-scope'
import {scopeControls,resumeAssignment} from './resume-controls'
import {resumeLibrary} from './resume-library'
import './style.css'
import './resume.css'
import './workspace.css'

type Item = { id:number|null, archived:boolean, company:string, position:string, status:string, notes:string, details:Details }
const stages:Record<string,string> = Object.assign(Object.create(null),{
  saved:t("Сохранена"), applied:t("Отклик отправлен"), review:t("На рассмотрении"),
  invited:t("Приглашение"), scheduled:t("Интервью назначено"), interviewed:t("Интервью пройдено"),
  waiting:t("Ожидание ответа"), task:t("Тестовое задание"), negotiation:t("Переговоры"),
  offer:t("Получен оффер"), accepted:t("Оффер принят"), declined:t("Оффер отклонён"),
  rejected:t("Отказ работодателя"), withdrawn:t("Отказ кандидата"), silent:t("Нет ответа"),
  closed:t("Закрыта")
})
document.documentElement.lang=language
document.body.innerHTML = `
<a class="skip" href="#workspace">${t("К содержимому")}</a>
<div class="window-space" data-tauri-drag-region aria-hidden="true"></div>
<aside><div class="brand"><img src="${logo}" width="34" height="34" alt=""><b>OfferSteps</b></div>
<nav aria-label="${t("Навигация")}">${navigation()}</nav>
<div class="demo-indicator" id="demo-indicator" role="status" hidden></div>
<div class="sidebar-locales" role="group" aria-label="Language / Язык"><button type="button" lang="ru" title="Русский" data-lang="ru">RU</button><button type="button" lang="en" title="English" data-lang="en">EN</button></div>
<div class="sidebar-foot">${icon('shield')}<span>${t("Данные на устройстве")}</span></div></aside>
<main id="workspace" tabindex="-1">
<header class="page-head"><div class="page-heading"><p class="eyebrow"></p><div class="title-line"><h1 id="view-title"></h1><span id="record-count" hidden></span></div><p class="subtitle"></p></div>
<div class="page-actions"><button type="button" id="export-data" title="${exportLabel}" hidden>${icon('backups')}<span>${exportLabel}</span></button>
<button class="primary" id="add" title="${t("Новая вакансия")}">${icon('plus')}<span>${t("Вакансия")}</span></button></div></header>
<div class="resume-scope" id="resume-scope" aria-label="${tr('Область просмотра резюме','Résumé scope')}" role="group"></div>
<div id="resume-saved" class="scope-result" role="status" hidden></div>
<div class="tools">
<label class="search-box">${icon('search')}<input id="search" type="search" placeholder="${t("Поиск по вакансиям и заметкам")}" aria-label="${t("Поиск")}"></label>
<select id="filter" aria-label="${t("Статус")}"><option value="">${t("Все статусы")}</option></select>
<select id="sort" aria-label="${t("Сортировка")}"><option value="newest">${t("Сначала новые")}</option><option value="oldest">${t("Сначала старые")}</option><option value="company">${t("По компании")}</option><option value="position">${t("По должности")}</option><option value="rating">${t("По оценке")}</option><option value="applied_on">${t("По дате отклика")}</option><optgroup label="${t("Группировка")}"><option value="group_company">${t("Компании")}</option><option value="group_status">${t("Статусы")}</option><option value="group_source">${t("Источники")}</option></optgroup></select>
</div>
<section id="view" aria-labelledby="view-title"></section>
<footer id="pager" hidden><button id="prev">${t("← Назад")}</button><span></span><button id="next">${t("Далее →")}</button></footer>
</main>
<dialog id="editor" aria-labelledby="editor-title"><form>
<header><h2 id="editor-title"></h2><button type="button" id="cancel" aria-label="${t("Закрыть")}">✕</button></header>
<div id="draft-notice" role="status" hidden></div>
<label>${t("Компания")}<input id="company" required autofocus pattern=".*\\S.*"></label>
<label>${t("Должность")}<input id="position" required pattern=".*\\S.*"></label>
<label>${t("Статус")}<select id="status"></select></label>
<div id="status-tools"></div><div id="resume-assignment"></div>
<label class="archive-option" id="follow-up" hidden><input type="checkbox"> ${t("Предложить письмо через 24 часа после сохранения")}</label>
<button type="button" id="remind">${t("＋ Напоминание по вакансии")}</button>
<label class="archive-option"><input type="checkbox" id="archived"> ${t("В архиве")}</label>
<label>${t("Заметки")}<textarea id="notes" rows="4"></textarea></label>
<details id="steps"><summary>${t("Этапы отбора")}</summary></details>
<div id="details"></div>
<details id="history"><summary>${t("История статусов")}</summary><ol></ol></details>
<footer><button type="button" id="delete">${t("Удалить")}</button><button class="primary">${t("Сохранить")}</button></footer>
</form></dialog>`
const el = <T extends HTMLElement = HTMLElement>(selector:string) => document.querySelector<T>(selector)!
const button = (id:string) => el<HTMLButtonElement>('#'+id)
if (/Mac/.test(navigator.platform) && '__TAURI_INTERNALS__' in window) document.documentElement.dataset.platform='mac'
for(const choice of document.querySelectorAll<HTMLButtonElement>('[data-lang]')){
  const lang=choice.dataset.lang==='en'?'en':'ru'
  choice.ariaPressed=String(language===lang)
  choice.onclick=()=>setLanguage(lang)
}
const steps = stageEditor(el<HTMLDetailsElement>("#steps"))
const editor = detailsEditor(el('#details'))
const assignment=resumeAssignment(el('#resume-assignment'))
const readDetails=():Details=>({...editor.read(),resume_version_id:assignment.read()})
function detailsForSave():Details{
  const data=readDetails()
  // Omit untouched links on edits so a stale card or concurrent import cannot
  // write an old version back over a newer explicit assignment.
  if(current!==null&&!assignment.changed())delete data.resume_version_id
  return data
}
const modal = el<HTMLDialogElement>('#editor')
const archiveOption=el<HTMLInputElement>('#archived')
const events:Record<string,string>=Object.assign(Object.create(null),{...stages,archived:t("Перенесена в архив"),restored:t("Возвращена из архива")})
const status = el<HTMLSelectElement>('#status')
const company = el<HTMLInputElement>('#company')
const position = el<HTMLInputElement>('#position')
const notes = el<HTMLTextAreaElement>('#notes')
const resetNotePreview=noteEditor(notes)
for(const [key,value] of Object.entries(stages)) status.add(new Option(value,key))
const filter=el<HTMLSelectElement>('#filter')
const sort=el<HTMLSelectElement>('#sort')
try{const saved=localStorage.getItem('offersteps.sort');if(saved&&Array.from(sort.options).some(o=>o.value===saved))sort.value=saved}catch{}
const search=el<HTMLInputElement>('#search')
for(const [key,value] of Object.entries(stages)) filter.add(new Option(value,key))
const catalog=statusCatalog(el('#status-tools'),status,filter,stages,events)
const resetHistory=recordHistory(el<HTMLDetailsElement>('#history'),events)
window.addEventListener('offersteps-imported',async e=>{
  clearDrafts()
  const replaced=!!(e as CustomEvent<{replaced?:boolean}>).detail?.replaced
  if(replaced){resetScopes();refreshTransferRoles(true)}
  const revision=++registryRevision
  scopesReady=false;button('add').disabled=true
  await Promise.all([catalog.refresh(),refreshCatalog()])
  if(revision!==registryRevision)return
  scopesReady=true;button('add').disabled=false
  renderScopes(currentPage());refreshTransferRoles(replaced)
  if(currentPage()!=='backups')button(currentPage()).click()
})
const catalogReady=catalog.refresh()
let timer=0
function refresh(){
  offset=0
  void load()
}
filter.onchange=refresh
sort.onchange=()=>{
  try{localStorage.setItem('offersteps.sort',sort.value)}catch{}
  refresh()
}
search.oninput=()=>{
  clearTimeout(timer)
  timer=window.setTimeout(refresh,160)
}
let archived=false, offset=0, request=0
let demo=false
let current:number|null=null
let stageReady=Promise.resolve(),formSession=0
const draftSnapshot=()=>({
  company:company.value,position:position.value,notes:notes.value,status:status.value,
  archived:archiveOption.checked,details:readDetails(),stages:steps.read(),
  followUp:el<HTMLInputElement>('#follow-up input').checked
})
const drafts=draftRecovery<ReturnType<typeof draftSnapshot>>(el('#draft-notice'),el<HTMLFormElement>('#editor form'),draftSnapshot,async data=>{
  const session=formSession
  await stageReady
  if(session!==formSession||!modal.open||!data||typeof data.company!=='string'||typeof data.position!=='string'||typeof data.notes!=='string'||!data.details||!Object.hasOwn(stages,data.status))return false
  if(!assignment.canRecover(data.details)||data.stages&&!steps.recover(data.stages))return false
  assignment.recover(data.details)
  company.value=data.company;position.value=data.position;notes.value=data.notes;archiveOption.checked=data.archived
  status.value=data.status;status.dispatchEvent(new Event('change'))
  el<HTMLInputElement>('#follow-up input').checked=data.followUp
  editor.reset(data.details);resetNotePreview()
  return true
})
function closeEditor(){
  if(!modal.open)return
  ++formSession;drafts.finish()
  modal.close()
}
function edit(item:Item={id:null,archived:false,company:'',position:'',status:'saved',notes:'',details:{}}){
  if(!scopesReady)return
  ++formSession
  current=item.id
  assignment.reset(item.details,item.id===null)
  editor.reset(item.details)
  stageReady=steps.reset(item.id)
  el('#editor h2').textContent=current?t("Карточка вакансии"):t("Новая вакансия")
  company.value=item.company
  position.value=item.position
  resetNotePreview()
  notes.value=item.notes
  archiveOption.checked=item.archived
  if(!Array.from(status.options).some(option=>option.value===item.status))status.add(new Option(item.status,item.status))
  status.value=item.status
  el('#follow-up').hidden=true
  el<HTMLInputElement>('#follow-up input').checked=false
  status.onchange=()=>el('#follow-up').hidden=status.value!=='interviewed'||item.status==='interviewed'
  button('remind').hidden=!current||item.archived
  button('remind').onclick=()=>tasks.edit(undefined,item.id,item.company)
  button('delete').hidden=!current
  catalog.reset()
  resetHistory(current)
  // Match pre-migration drafts, whose base record had no structured link.
  if(item.details.resume_version_id===null){
    const details={...item.details};delete details.resume_version_id
    drafts.start(current,{...item,details})
  }else drafts.start(current,item)
  modal.showModal()
}
let lastListKey=''
async function load(){
  const seq=++request
  present(archived?'archive':'active')
  el('.tools').hidden=false
  const panel=el('#view')
  const key=(archived?'archive:':'active:')+scopeKey(effectiveScope(archived?'archive':'active'))
  if(lastListKey!==key){lastListKey=key;panel.replaceChildren()}
  panel.setAttribute('aria-busy','true')
  button('prev').disabled=button('next').disabled=true
  try{
    filter.hidden=false
    const {items:rows,total}=await invoke<{items:Summary[],total:number}>('list',{scope:effectiveScope(archived?'archive':'active'),filter:{
      offset,archived,status:filter.value,query:search.value,sort:sort.value
    }})
    await catalogReady
    if(seq!==request)return
    el('#record-count').textContent=String(total)
    el('#record-count').hidden=false
    if(!rows.length && offset){offset=Math.max(0,Math.floor((total-1)/100)*100);void load();return}
    el('#pager').hidden=total<=100
    el('#pager span').textContent=String(offset/100+1)
    button('prev').disabled=!offset
    button('next').disabled=offset+rows.length>=total
    if(!rows.length){
      if(search.value.trim()||filter.value){
        panel.innerHTML=emptyState('search',t("Ничего не найдено"),t("Попробуйте другой запрос или сбросьте фильтры."),t("Сбросить фильтры"))
        el('article button').onclick=()=>{search.value=filter.value='';refresh()}
        return
      }
      if(effectiveScope(archived?'archive':'active').kind!=='all'){
        panel.innerHTML=emptyState('profiles',tr('В этом срезе нет вакансий','No applications in this scope'),tr('Посмотрите все резюме на этой странице или выберите другой профиль.','View all résumés on this page, or choose a different profile.'),tr('Показать все резюме','Show all résumés'))
        panel.querySelector('button')!.onclick=()=>{setPageScope(archived?'archive':'active',{kind:'all'});refresh()}
        return
      }
      panel.innerHTML=archived?emptyState('archive',t("Архив пуст"),t("Здесь будут вакансии, которые вы перенесёте в архив.")):emptyState('active',t("Добавьте первую вакансию"),t("Для начала достаточно компании и должности."),t("Добавить вакансию"))
      if(!archived) el('article button').onclick=()=>edit()
      return
    }
    panel.replaceChildren(applicationTable(rows,stages,archived,sort.value,openApplication,async()=>{
      if(seq!==request)return
      const scroller=panel.querySelector('.table-scroll')!
      const {scrollLeft,scrollTop}=scroller
      await load()
      if(request===seq+1)panel.querySelector('.table-scroll')?.scrollTo(scrollLeft,scrollTop)
    }))
  }catch{
    if(seq!==request)return
    el('#pager').hidden=true
    panel.innerHTML=emptyState('active',t("Не удалось загрузить вакансии"),t("Проверьте, что OfferSteps запущен как приложение."),t("Повторить"))
    panel.querySelector('button')!.onclick=refresh
  }finally{if(seq===request)panel.removeAttribute('aria-busy')}
}
async function openApplication(id:number,showSteps=false){
  const seq=request
  try {
    const item=await invoke<Item>('application',{id})
    if(seq===request&&!modal.open){
      edit(item)
      if(!showSteps)return
      el<HTMLDetailsElement>('#steps').open=true
      el('#steps').scrollIntoView({block:'center'})
    }
  }catch{if(seq===request)alert(t("Вакансия недоступна"))}
}
const tasks=reminders(openApplication,()=>button('reminders').click())
const activity=timeline(events,openApplication)
const comparison=offers(stages,openApplication)
const directory=companies(events,openApplication)
const kanban=board(stages,openApplication,catalog.custom)
const schedule=calendar(openApplication,tasks.open)
const report=funnel(openApplication)
function emptyState(symbol:string,title:string,description:string,action=''){
  // Every argument is a static interface string, never a database value.
  return `<article class="blank"><div class="blank-mark">${icon(symbol)}</div><h2>${title}</h2><p>${description}</p>${action?`<button>${action}</button>`:''}</article>`
}
const currentPage=()=>document.body.dataset.view??'active'
let scopesReady=false,registryRevision=0
const renderScopes=scopeControls(el('#resume-scope'),()=>{
  const page=currentPage()
  if(scopedPage(page)||page==='profiles')button(page).click()
  else renderScopes(page)
},page=>button(page).click())
function present(page:string){
  el('#resume-saved').hidden=true
  if(!drillScope(page))clearDrill()
  if(page!=='active'&&page!=='archive')lastListKey=''
  renderScopes(page)
  const [title,subtitle]=destinations[page]
  for(const btn of document.querySelectorAll<HTMLButtonElement>('nav button')){
    const active=btn.id===page
    btn.ariaPressed=String(active)
    if(active)btn.setAttribute('aria-current','page')
    else btn.removeAttribute('aria-current')
  }
  el('h1').textContent=title
  el('.eyebrow').textContent=groups.find(([,ids])=>ids.includes(page))?.[0]??''
  el('.subtitle').textContent=subtitle
  el('#record-count').hidden=true
  button('export-data').hidden=!(page==='active'||page==='archive'||page==='analytics'||page==='dashboard'&&!demo)
  if(demo){try{localStorage.setItem('offersteps.demo.last-view',page)}catch{ /* Preserve the current view during this session. */ }}
  if(document.body.dataset.view!==page){document.body.dataset.view=page;window.scrollTo(0,0)}
}
function showPage(page:string,_title:string){
  clearTimeout(timer)
  const seq=++request
  present(page)
  el('#view').removeAttribute('aria-busy')
  el('.tools').hidden=el('#pager').hidden=true
  return seq
}
button('dashboard').onclick=async()=>{
  const seq=showPage('dashboard',t("Обзор"))
  const panel=el('section')
  panel.textContent=t("Загрузка…")
  try{
    const view=await dashboard(events,openApplication,(date,step)=>{
      setDrill('analytics',effectiveScope('dashboard'),'dashboard')
      report.selectDay(date,step)
      button('analytics').click()
    },tasks.open,key=>{
      setDrill('active',effectiveScope('dashboard'),'dashboard')
      archived=false;offset=0;search.value='';filter.value=key
      void load()
    })
    if(seq===request){
      panel.replaceChildren(view)
      if(demo)panel.prepend(demoWelcome(()=>button('analytics').click(),goToExport))
    }
  }catch{if(seq===request)panel.textContent=t("Не удалось загрузить обзор")}
}
button('profiles').onclick=()=>{
  showPage('profiles',tr('Резюме','Résumés'))
  el('section').replaceChildren(resumeLibrary(()=>renderScopes(currentPage())))
}
button('backups').onclick=()=>{
  showPage('backups',t("Данные"))
  el('section').replaceChildren(transfer(),backups())
}
function goToExport(){
  const source=currentPage(),scope=effectiveScope(source)
  button('backups').click()
  if(scope.kind!=='all')configureCardExport(el('#view .data-transfer'),scope,source==='archive'?'archived':source==='active'?'active':'all')
  // The Data view owns export formats and confirmation. Navigation alone
  // must never create or write an export file.
  const target=el<HTMLElement>('#view').querySelector<HTMLSelectElement>('[data-format]')
  target?.focus({preventScroll:true})
  target?.scrollIntoView({block:'center'})
}
button('export-data').onclick=goToExport
button('reminders').onclick=()=>{
  showPage('reminders',t("Напоминания"))
  el('section').replaceChildren(tasks.root)
  void tasks.refresh()
}
button('timeline').onclick=()=>{
  showPage('timeline',t("История"))
  el('section').replaceChildren(activity.root)
  void activity.refresh()
}
button('offers').onclick=()=>{
  showPage('offers',t("Офферы"))
  el('section').replaceChildren(comparison.root)
  void comparison.refresh(true)
}
button('companies').onclick=()=>{
  showPage('companies',t("Компании"))
  el('section').replaceChildren(directory.root)
  void directory.refresh()
}
button('board').onclick=async()=>{
  const seq=showPage('board',t("Доска"))
  el('section').replaceChildren(kanban.root)
  await catalogReady
  if(seq===request)void kanban.refresh()
}
button('calendar').onclick=()=>{
  showPage('calendar',t("Календарь"))
  el('section').replaceChildren(schedule.root)
  void schedule.refresh()
}
button('analytics').onclick=async()=>{
  const seq=showPage('analytics',t("Аналитика"))
  const panel=el('section')
  const overview=elOrCreateOverview()
  panel.replaceChildren(report.root,insights(openApplication),overview)
  await report.refresh()
  function elOrCreateOverview(){
    const details=document.createElement('details')
    details.className='overview'
    details.innerHTML=`<summary>${effectiveScope('analytics').kind==='all'?t("Все вакансии за всё время"):tr('Итоги выбранного профиля за всё время','All-time totals for this scope')}</summary>`
    details.ontoggle=async()=>{
      if(!details.open||details.childElementCount>1)return
      details.ontoggle=null
      try{
        const view=await analytics()
        if(seq===request)details.append(view)
      }catch{details.append(t("Не удалось загрузить статистику"))}
    }
    return details
  }
}
button('active').onclick=()=>{archived=false;offset=0;void load()}
button('archive').onclick=()=>{archived=true;offset=0;void load()}
button('prev').onclick=()=>{offset-=100;void load()}
button('next').onclick=()=>{offset+=100;void load()}
button('add').onclick=()=>edit()
button('cancel').onclick=()=>{if(!pending)closeEditor()}
let pending=false
async function update(deleting:boolean){
  if(pending)return
  pending=true
  modal.inert=true
  modal.setAttribute('aria-busy','true')
  let savedOutside:{id:number,source:string}|null=null
  try{
    if(deleting)await invoke('remove',{id:current})
    else{
      const id=await invoke<number>('save',{stages:steps.read(),item:{id:current,archived:archiveOption.checked,company:company.value,position:position.value,status:status.value,notes:notes.value,details:detailsForSave()}})
      if(scopedPage(currentPage())&&!matchesScope(effectiveScope(currentPage()),assignment.read()))savedOutside={id,source:currentPage()}
      if(!current || archived!==archiveOption.checked){offset=0;search.value=filter.value=''}
      archived=archiveOption.checked
      if(!archived&&!el('#follow-up').hidden&&el<HTMLInputElement>('#follow-up input').checked){
        closeEditor()
        tasks.edit(undefined,id,company.value,true)
      }
    }
    closeEditor()
    if(button('dashboard').ariaPressed==='true')button('dashboard').click()
    else if(report.root.isConnected)button('analytics').click()
    else if(tasks.root.isConnected)await tasks.refresh()
    else if(activity.root.isConnected)await activity.refresh()
    else if(comparison.root.isConnected)await comparison.refresh(true)
    else if(directory.root.isConnected)await directory.refresh()
    else if(kanban.root.isConnected)await kanban.refresh()
    else if(schedule.root.isConnected)await schedule.refresh()
    else if(currentPage()==='profiles'||currentPage()==='backups')button(currentPage()).click()
    else await load()
    if(savedOutside&&currentPage()===savedOutside.source){
      const id=savedOutside.id,notice=el('#resume-saved'),open=document.createElement('button')
      open.type='button';open.textContent=tr('Открыть карточку','Open application');open.onclick=()=>void openApplication(id)
      notice.replaceChildren(tr('Отклик сохранён вне текущего среза.','Application saved outside the current résumé scope.'),open);notice.hidden=false
    }
  }catch{alert(t("Не удалось записать изменения. Попробуйте ещё раз."))}
  finally{pending=false;modal.inert=false;modal.removeAttribute('aria-busy')}
}
modal.oncancel=e=>{e.preventDefault();if(!pending)closeEditor()}
button('delete').onclick=()=>{if(confirm(t("Удалить вакансию вместе с историей?"))) void update(true)}
el('#editor form').onsubmit=e=>{e.preventDefault();void update(false)}
window.onkeydown=e=>{
  if(e.isComposing||e.altKey||document.querySelector('dialog[open]')||button('add').disabled)return
  if(!e.metaKey&&!e.ctrlKey)return
  if(e.code==='KeyN'){e.preventDefault();edit()}
  if(e.code==='KeyF'){
    const input=el('#workspace').querySelector<HTMLInputElement>('input[type=search]:not([hidden])')
    if(input&&input.getClientRects().length){e.preventDefault();input.focus();input.select()}
  }
}
async function initialize(){
  el('aside nav').inert=true;el('#resume-scope').inert=true;button('add').disabled=true
  const results=await Promise.all([isDemo(),refreshCatalog()])
  demo=results[0]
  initScopes(demo);scopesReady=true;button('add').disabled=false;el('aside nav').inert=false;el('#resume-scope').inert=false
  if(request&&scopedPage(currentPage()))button(currentPage()).click()
  if(demo){
    demoBadge(el('#demo-indicator'))
    const alreadySelected=document.body.dataset.view
    if(request){
      if(alreadySelected)present(alreadySelected)
      if(alreadySelected==='dashboard'&&el('#view').querySelector('.dashboard')&&!el('#view').querySelector('.demo-welcome'))
        el('#view').prepend(demoWelcome(()=>button('analytics').click(),goToExport))
      return
    }
    let page='dashboard'
    try{
      const saved=localStorage.getItem('offersteps.demo.last-view')
      if(saved&&Object.hasOwn(destinations,saved))page=saved
    }catch{ /* A fresh demo defaults to the overview. */ }
    button(page).click()
  }else if(!request)void load()
}
void initialize()
