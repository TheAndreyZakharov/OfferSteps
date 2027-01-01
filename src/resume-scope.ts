import {invoke} from '@tauri-apps/api/core'
import {language} from './locale'

export const tr=(ru:string,en:string)=>language==='ru'?ru:en
export type ResumeScope={kind:'all'}|{kind:'unassigned'}|{kind:'profile'|'version',id:number}
export type ResumeProfile={id:number,name:string,archived:boolean}
export type ResumeVersion={id:number,profile_id:number,label:string,archived:boolean,has_pdf:boolean,pdf_bytes:number}
export type ResumeCatalog={profiles:ResumeProfile[],versions:ResumeVersion[]}
const all:ResumeScope={kind:'all'}
let data:ResumeCatalog={profiles:[],versions:[]},ready=false,revision=0
const pageIds=['active','archive','board','calendar','reminders','companies','offers','timeline','analytics','dashboard']
export const scopedPage=(page:string)=>pageIds.includes(page)
export const catalog=()=>data
export const catalogAvailable=()=>ready
export async function refreshCatalog(){
  const rev=++revision
  try{
    const result=await invoke<ResumeCatalog>('resume_catalog')
    if(!Array.isArray(result?.profiles)||!Array.isArray(result?.versions))throw Error('catalog')
    if(rev===revision){data=result;ready=true}
  }catch{if(rev===revision)ready=false}
  return ready
}
export const scopeKey=(s:ResumeScope):string=>'id' in s?s.kind+':'+s.id:s.kind
export function scopeFromKey(value:string):ResumeScope|null{
  if(value==='all'||value==='unassigned')return {kind:value}
  const match=/^(profile|version):([1-9]\d*)$/.exec(value)
  const id=Number(match?.[2])
  return match&&Number.isSafeInteger(id)?{kind:match[1] as 'profile'|'version',id}:null
}
const archivedLabel=tr('архив','archived')
export function scopeLabel(s:ResumeScope):string{
  if(s.kind==='all')return tr('Все резюме','All résumés')
  if(s.kind==='unassigned')return tr('Без привязки','Unassigned')
  if(s.kind==='profile'){
    const p=data.profiles.find(p=>p.id===s.id)
    if(p)return p.name+(p.archived?' · '+archivedLabel:'')
  }else{
    const v=data.versions.find(v=>v.id===s.id),p=data.profiles.find(p=>p.id===v?.profile_id)
    if(v&&p)return p.name+' · '+v.label+(v.archived||p.archived?' · '+archivedLabel:'')
  }
  return tr('Недоступно','Unavailable')+' #'+s.id
}
export function assignable(v:ResumeVersion){return !v.archived&&data.profiles.some(p=>p.id===v.profile_id&&!p.archived)}
export function scopeOptions(select:HTMLSelectElement,options:{inherit?:string,versionsOnly?:boolean}={}){
  select.replaceChildren()
  if(options.inherit)select.add(new Option(options.inherit,'inherit'))
  if(!options.versionsOnly)for(const s of [all,{kind:'unassigned'}] as const)select.add(new Option(scopeLabel(s),scopeKey(s)))
  for(const p of data.profiles){
    const group=document.createElement('optgroup');group.label=p.name+(p.archived?' · '+archivedLabel:'')
    if(!options.versionsOnly)group.append(new Option(tr('Вся роль','Entire role')+' · '+p.name,'profile:'+p.id))
    for(const v of data.versions.filter(v=>v.profile_id===p.id)){
      group.append(new Option(scopeLabel({kind:'version',id:v.id}),'version:'+v.id))
    }
    select.append(group)
  }
}
// A database replacement may reuse numeric IDs. Only reset these dedicated
// display preferences on an explicit restore/full import, never after edits.
let prefix='offersteps.resume-scope.v1.prod.',global:ResumeScope=all
const overrides=new Map<string,ResumeScope>()
let transient:{page:string,scope:ResumeScope,source:string}|null=null
const read=(key:string)=>{try{return scopeFromKey(localStorage.getItem(prefix+key)??'')}catch{return null}}
function store(key:string,s:ResumeScope|null){try{if(s)localStorage.setItem(prefix+key,scopeKey(s));else localStorage.removeItem(prefix+key)}catch{/* Session-only display preferences. */}}
export function initScopes(demo:boolean){
  prefix='offersteps.resume-scope.v1.'+(demo?'demo':'prod')+'.'
  global=read('global')??all;overrides.clear()
  for(const id of pageIds){const value=read(id);if(value)overrides.set(id,value)}
}
export const globalScope=()=>global
export function setGlobal(s:ResumeScope){global=s;store('global',s)}
export const pageScope=(page:string)=>overrides.get(page)??null
export const drillScope=(page:string)=>transient?.page===page?transient:null
export function setDrill(page:string,scope:ResumeScope,source:string){transient={page,scope,source}}
export function clearDrill(){transient=null}
export function setPageScope(page:string,s:ResumeScope|null){
  if(!scopedPage(page))return
  clearDrill()
  if(s)overrides.set(page,s);else overrides.delete(page)
  store(page,s)
}
export const effectiveScope=(page:string):ResumeScope=>drillScope(page)?.scope??pageScope(page)??global
export function resetScopes(){data={profiles:[],versions:[]};ready=false;clearDrill();for(const key of ['global',...pageIds])store(key,null);global=all;overrides.clear()}
export function defaultVersion(){
  if(!ready)return null
  const s=globalScope()
  const list=data.versions.filter(assignable)
  if(s.kind==='version')return list.find(v=>v.id===s.id)?.id??null
  if(s.kind==='profile'){const eligible=list.filter(v=>v.profile_id===s.id);return eligible.length===1?eligible[0].id:null}
  return null
}

export function matchesScope(s:ResumeScope,id:number|null){
  if(s.kind==='all')return true
  if(s.kind==='unassigned')return id===null
  if(s.kind==='version')return id===s.id
  return data.versions.some(v=>v.id===id&&v.profile_id===s.id)
}
