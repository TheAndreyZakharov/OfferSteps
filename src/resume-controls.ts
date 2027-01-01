import {invoke} from '@tauri-apps/api/core'
import {assignable,catalog,catalogAvailable,clearDrill,defaultVersion,drillScope,effectiveScope,globalScope,pageScope,scopedPage,scopeFromKey,scopeKey,scopeLabel,scopeOptions,setGlobal,setPageScope,tr,type ResumeScope} from './resume-scope'
import type {Details} from './details'

function keepValue(select:HTMLSelectElement,s:ResumeScope){
  const key=scopeKey(s)
  if(!Array.from(select.options).some(o=>o.value===key))select.add(new Option(scopeLabel(s),key))
  select.value=key
}
export function scopeControls(host:HTMLElement,rerender:()=>void,back:(page:string)=>void){
  const global=document.createElement('select'),local=document.createElement('select')
  global.id='global-resume';local.id='page-resume'
  function labelled(title:string,control:HTMLSelectElement){
    const label=document.createElement('label'),caption=document.createElement('span');caption.textContent=title;label.append(caption,control);return label
  }
  const globalLabel=labelled(tr('Глобальный профиль','Global profile'),global)
  const localLabel=labelled(tr('На этой странице','This page'),local)
  const hint=document.createElement('span');hint.className='scope-hint'
  const reset=document.createElement('button');reset.textContent=tr('Сбросить','Reset');reset.type='button';reset.id='scope-reset'
  reset.title=tr('Снова использовать глобальный профиль','Follow the global profile again')
  const returnBtn=document.createElement('button');returnBtn.type='button';returnBtn.textContent=tr('← Вернуться','← Return')
  host.append(globalLabel,localLabel,reset,returnBtn,hint)
  let page=''
  global.onchange=()=>{const s=scopeFromKey(global.value);if(s){setGlobal(s);rerender()}}
  local.onchange=()=>{setPageScope(page,scopeFromKey(local.value));rerender()}
  reset.onclick=()=>{setPageScope(page,null);rerender();local.focus()}
  returnBtn.onclick=()=>{const source=drillScope(page)?.source;clearDrill();if(source)back(source)}
  return (id:string)=>{
    page=id
    const g=globalScope(),p=pageScope(page),d=drillScope(page)
    scopeOptions(global);keepValue(global,g)
    const inherit=tr('Как глобально','Use global')+' · '+scopeLabel(g)
    scopeOptions(local,{inherit})
    if(d||p)keepValue(local,effectiveScope(page));else local.value='inherit'
    const scoped=scopedPage(page)
    localLabel.hidden=!scoped;reset.hidden=!scoped||!p&&!d;returnBtn.hidden=!d
    host.dataset.overridden=String(scoped&&!!(p||d))
    global.disabled=local.disabled=!catalogAvailable()
    hint.textContent=!catalogAvailable()?tr('Библиотека резюме недоступна.','Résumé library unavailable.')
      :d?tr('Переход из обзора · временный выбор','From overview · temporary scope')
      :scoped&&p?tr('Только эта страница','Page override')
      :id==='profiles'?tr('Глобальная версия подставляется в новые отклики.','The global version is the default for new applications.')
      :id==='backups'?tr('Полные выгрузки и копии содержат все профили.','Full exports and backups include every profile.'):''
    const scope=effectiveScope(page)
    if(scope.kind!=='all'&&['companies','calendar','reminders'].includes(page)){
      const extra=page==='companies'?tr('Компании без вакансий видны в «Все резюме».','Companies without applications appear under All résumés.')
        :tr('Личные напоминания видны в «Все резюме». Уведомления не фильтруются.','Standalone reminders appear under All résumés. Notifications are not filtered.')
      hint.textContent=[hint.textContent,extra].filter(Boolean).join(' · ')
    }
    hint.hidden=!hint.textContent
  }
}
export function resumeAssignment(root:HTMLElement){
  const label=document.createElement('label'),select=document.createElement('select'),note=document.createElement('small')
  select.id='application-resume';label.htmlFor=select.id;label.textContent=tr('Резюме для этого отклика','Résumé for this application')
  note.id='application-resume-note';select.setAttribute('aria-describedby',note.id);root.append(label,select,note)
  const pdf=document.createElement('button'),result=document.createElement('small')
  pdf.type='button';pdf.textContent=tr('Сохранить копию PDF…','Save a PDF copy…');result.setAttribute('role','status')
  root.append(pdf,result)
  let generation=0
  const syncPdf=()=>{
    generation++;result.textContent='';pdf.disabled=false
    pdf.hidden=!catalog().versions.some(v=>v.id===Number(select.value)&&v.has_pdf)
  }
  select.addEventListener('change',syncPdf)
  pdf.onclick=async()=>{
    if(pdf.disabled||pdf.hidden)return
    const seq=generation,id=Number(select.value);pdf.disabled=true
    try{const saved=await invoke<boolean>('export_resume_pdf',{id});if(seq===generation)result.textContent=saved?tr('Копия PDF сохранена.','PDF copy saved.'):tr('Сохранение отменено.','Save cancelled.')}
    catch{if(seq===generation)result.textContent=tr('Не удалось сохранить копию PDF.','Could not save the PDF copy.')}
    finally{if(seq===generation)pdf.disabled=false}
  }
  const empty='unassigned'
  let saved:number|null=null,isNew=false
  function render(value:number|null,requiresChoice=false){
    const versions=catalog().versions.filter(v=>assignable(v)||v.id===saved)
    select.replaceChildren()
    if(requiresChoice){
      const prompt=new Option(tr('Выберите версию…','Choose a version…'),'');prompt.disabled=true;select.add(prompt)
    }
    select.add(new Option(tr('Без привязки','Unassigned'),empty))
    for(const v of versions)select.add(new Option(scopeLabel({kind:'version',id:v.id}),String(v.id)))
    if(value!==null&&!versions.some(v=>v.id===value))select.add(new Option(scopeLabel({kind:'version',id:value}),String(value)))
    select.value=value!==null?String(value):requiresChoice?'':empty
    syncPdf();select.required=requiresChoice
    select.disabled=!catalogAvailable()&&!requiresChoice
    note.textContent=requiresChoice?tr('У глобального выбора нет одной активной версии. Выберите резюме или оставьте отклик без привязки.','Your global selection has no single active version. Choose a résumé or leave this application unassigned.')
      :isNew?tr('Подставляется глобальная версия, а не фильтр страницы.','Defaults to the global version, not the page filter.')
      :tr('Смена профиля не меняет резюме у сохранённого отклика.','Changing the global profile does not change a saved application.')
  }
  return {
    reset(data:Details,newCard:boolean){
      saved=typeof data.resume_version_id==='number'?data.resume_version_id:null;isNew=newCard
      const value=newCard?defaultVersion():saved
      const g=globalScope()
      render(value,newCard&&!value&&(g.kind==='profile'||g.kind==='version'))
    },
    canRecover(data:Details){
      // An older draft has only the free-text résumé. Leave the original link
      // alone instead of erasing it or deriving an ID by display name.
      if(!Object.hasOwn(data,'resume_version_id'))return true
      const id=data.resume_version_id
      if(id!==null&&(typeof id!=='number'||id!==saved&&!catalog().versions.some(v=>v.id===id&&assignable(v))))return false
      return true
    },
    recover(data:Details){
      if(Object.hasOwn(data,'resume_version_id'))render(data.resume_version_id as number|null)
    },
    changed(){return (select.value&&select.value!==empty?Number(select.value):null)!==saved},
    read(){return select.value&&select.value!==empty?Number(select.value):null}
  }
}
