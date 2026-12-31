import {invoke} from '@tauri-apps/api/core'
import {language} from './locale'

const copy=language==='ru'?{
  add:'Создать свой статус',label:'Название статуса',apply:'Добавить',cancel:'Отмена',
  invalid:'Не удалось добавить статус. Введите уникальное название длиной до 128 символов.',load:'Не удалось загрузить свои статусы.',retry:'Повторить'
}:{
  add:'Create custom status',label:'Status name',apply:'Add',cancel:'Cancel',
  invalid:'Could not add this status. Use a unique name of up to 128 characters.',load:'Could not load custom statuses.',retry:'Try again'
}

export function statusCatalog(root:HTMLElement,select:HTMLSelectElement,filter:HTMLSelectElement,
  statuses:Record<string,string>,events:Record<string,string>){
  const builtins=Object.entries(statuses),added=new Set<string>()
  let revision=0
  root.className='status-tools'
  const toggle=document.createElement('button')
  toggle.type='button';toggle.textContent=copy.add;toggle.setAttribute('aria-expanded','false')
  const editor=document.createElement('div')
  const label=document.createElement('label')
  const name=document.createElement('input')
  name.maxLength=128;name.autocomplete='off'
  label.append(copy.label,name)
  const apply=document.createElement('button'),cancel=document.createElement('button')
  apply.type=cancel.type='button';apply.textContent=copy.apply;cancel.textContent=copy.cancel
  const message=document.createElement('div');message.setAttribute('role','status')
  editor.append(label,apply,cancel);editor.hidden=true
  root.append(toggle,editor,message)
  const reset=()=>{
    editor.hidden=true;toggle.hidden=false;toggle.setAttribute('aria-expanded','false')
    name.value='';message.replaceChildren()
  }
  function sync(values:string[]){
    const was=select.value,active=filter.value
    for(const key of added){delete statuses[key];delete events[key]}
    added.clear()
    for(const value of values){
      if(builtins.some(([key])=>key===value))continue
      added.add(value)
      // Own properties only, including valid user labels such as 'constructor'.
      for(const registry of [statuses,events])
        Object.defineProperty(registry,value,{value,writable:true,enumerable:true,configurable:true})
    }
    select.replaceChildren(...Object.entries(statuses).map(([key,text])=>new Option(text,key)))
    const all=filter.options[0]
    filter.replaceChildren(all,...Object.entries(statuses).map(([key,text])=>new Option(text,key)))
    select.value=Object.hasOwn(statuses,was)?was:'saved'
    filter.value=Object.hasOwn(statuses,active)?active:''
  }
  async function refresh(){
    const seq=++revision
    try{const values=await invoke<string[]>('custom_statuses');if(seq===revision)sync(values)}
    catch{
      if(seq!==revision)return
      const retry=document.createElement('button');retry.type='button';retry.textContent=copy.retry
      retry.onclick=()=>{message.replaceChildren();void refresh()}
      message.replaceChildren(copy.load,' ',retry)
    }
  }
  toggle.onclick=()=>{editor.hidden=false;toggle.hidden=true;toggle.setAttribute('aria-expanded','true');name.focus()}
  cancel.onclick=()=>{reset();toggle.focus()}
  const add=async()=>{
    if(apply.disabled)return
    const value=name.value.trim()
    if(!value){name.focus();return}
    const seq=++revision
    apply.disabled=cancel.disabled=true
    try{
      const values=await invoke<string[]>('add_custom_status',{name:value})
      if(seq!==revision)return
      sync(values);select.value=value;select.dispatchEvent(new Event('change'));reset();select.focus()
    }catch{message.textContent=copy.invalid}
    finally{apply.disabled=cancel.disabled=false}
  }
  apply.onclick=()=>void add()
  name.onkeydown=e=>{
    if(e.isComposing)return
    if(e.key==='Enter'){e.preventDefault();void add()}
    if(e.key==='Escape'){e.preventDefault();e.stopPropagation();reset();toggle.focus()}
  }
  return {refresh,reset,custom:()=>[...added]}
}
