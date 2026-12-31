import {language} from './locale'

const prefix='offersteps.editor-draft.v1:'
const retention=7*86400000
const text=language==='en'?{
  found:'You have unsaved changes from your last session.',restore:'Recover draft',discard:'Discard draft',
  stale:'The saved application has changed since this draft. The draft was not applied.',
  unavailable:'This draft cannot be recovered against the current stages.',
  full:'This draft could not be backed up locally. Use Save to keep your changes.'
}:{
  found:'С прошлого сеанса остались несохранённые изменения.',restore:'Вернуть черновик',discard:'Удалить черновик',
  stale:'Сохранённая вакансия изменилась после создания черновика. Черновик не применён.',
  unavailable:'Этот черновик не подходит к текущей версии этапов.',
  full:'Не удалось записать черновик на устройстве. Нажмите «Сохранить», чтобы оставить изменения.'
}

/** A conflict hint, not a security hash. Snapshot versions separately protect
 * interview edits in SQLite. The fingerprint avoids storing a second original. */
function fingerprint(value:string){
  let n=2166136261
  for(let i=0;i<value.length;i++)n=Math.imul(n^value.charCodeAt(i),16777619)
  return value.length+':'+(n>>>0).toString(16)
}
type Stored<T>={at:number,base:string,payload:T}
function keys(){return Object.keys(localStorage).filter(key=>key.startsWith(prefix))}
export function clearDrafts(){
  try{for(const key of keys())localStorage.removeItem(key)}catch{ /* Storage may be unavailable. */ }
}
export function draftRecovery<T>(root:HTMLElement,form:HTMLFormElement,read:()=>T,apply:(value:T)=>Promise<boolean>){
  let key='',base='',timer=0,dirty=false
  function remove(){try{localStorage.removeItem(key)}catch{ /* Best effort cleanup. */ }}
  function hide(){root.hidden=true;root.replaceChildren()}
  function finish(){window.clearTimeout(timer);dirty=false;remove();key='';hide()}
  function save(){
    window.clearTimeout(timer)
    if(!key||!dirty)return
    try{
      const json=JSON.stringify({at:Date.now(),base,payload:read()})
      if(json.length>650000)throw Error('Draft is too large')
      localStorage.setItem(key,json);dirty=false
    }catch{root.hidden=false;root.textContent=text.full}
  }
  function changed(){
    if(!key)return
    hide();dirty=true;window.clearTimeout(timer);timer=window.setTimeout(save,300)
  }
  form.addEventListener('input',changed)
  form.addEventListener('offersteps-stage-change',changed)
  window.addEventListener('pagehide',save)
  document.addEventListener('visibilitychange',()=>{if(document.hidden)save()})
  function start(id:number|null,original:unknown){
    window.clearTimeout(timer);dirty=false;hide()
    if(!('__TAURI_INTERNALS__' in window))return
    key=prefix+String(id??'new');base=fingerprint(JSON.stringify(original))
    let record:Stored<T>|null=null
    try{
      const now=Date.now(),recent:{at:number,key:string}[]=[]
      for(const savedKey of keys()){
        try{
          const record=JSON.parse(localStorage.getItem(savedKey)??'null') as Stored<T>|null
          if(!record||!Number.isFinite(record.at)||record.at<now-retention) localStorage.removeItem(savedKey)
          else recent.push({at:record.at,key:savedKey})
        }catch{localStorage.removeItem(savedKey)}
      }
      recent.sort((a,b)=>b.at-a.at).slice(12).forEach(x=>localStorage.removeItem(x.key))
      record=JSON.parse(localStorage.getItem(key)??'null') as Stored<T>|null
    }catch{return}
    if(!record)return
    const matches=record.base===base
    const message=document.createElement('span')
    message.textContent=matches?text.found:text.stale
    const recover=document.createElement('button'),discard=document.createElement('button')
    recover.type=discard.type='button';recover.textContent=text.restore;discard.textContent=text.discard
    discard.onclick=()=>{remove();hide()}
    recover.hidden=!matches
    const capturedKey=key
    recover.onclick=async()=>{
      recover.disabled=true
      try{
        const ok=await apply(record!.payload)
        if(key!==capturedKey)return
        if(ok){hide();dirty=true;save()}else message.textContent=text.unavailable
      }catch{if(key===capturedKey)message.textContent=text.unavailable}
      finally{recover.disabled=false}
    }
    root.hidden=false;root.append(message,recover,discard)
  }
  return {start,finish}
}
