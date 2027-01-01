import {effectiveScope,scopeKey} from './resume-scope'
import { t, language } from './locale'
import { invoke } from '@tauri-apps/api/core'
import type { Summary } from './table'

type Page={items:Summary[],total:number}
type Lane={name:string,states:string[]}
const standardLanes:Lane[]=[
  {name:t("Сохранено"),states:['saved']},
  {name:t("Отклик"),states:['applied','review']},
  {name:t("Приглашение"),states:['invited','scheduled']},
  {name:t("Интервью"),states:['interviewed','task','waiting']},
  {name:t("Переговоры"),states:['negotiation']},
  {name:t("Оффер"),states:['offer','accepted']},
  {name:t("Завершено"),states:['closed','rejected','withdrawn','declined','silent']}
]

export function board(statuses:Record<string,string>,open:(id:number)=>Promise<void>,custom:()=>string[]){
  const root=document.createElement('div')
  root.className='board'
  let generation=0
  let drag:Summary|null=null
  const offsets=new Map<string,number>()
  const pageSize=20
  const notice=document.createElement('div')
  notice.setAttribute('role','status')
  notice.textContent=t("Перетащите карточку в колонку или выберите статус в карточке.")
  const grid=document.createElement('div')
  grid.className='lanes'
  root.append(notice,grid)

  async function move(item:Summary,status:string){
    if(item.status===status||root.inert)return
    root.inert=true
    try{
      await invoke('change_applications',{ids:[item.id],change:{field:'status',value:status}})
      notice.textContent=item.company+' · '+statuses[status]
      await refresh()
    }catch{
      notice.textContent=t("Не удалось изменить статус. Повторите попытку.")
    }finally{root.inert=false}
  }

  function card(item:Summary){
    const node=document.createElement('div')
    node.className='job'
    node.draggable=true
    const link=document.createElement('button')
    link.textContent=item.company
    link.onclick=()=>void open(item.id)
    const role=document.createElement('div')
    role.textContent=item.position
    const state=document.createElement('select')
    state.ariaLabel=`${t("Статус ·")} `+item.company
    for(const [key,label] of Object.entries(statuses))state.add(new Option(label,key))
    state.value=item.status
    state.onchange=()=>{
      const target=state.value
      state.value=item.status
      void move(item,target)
    }
    node.append(link,role)
    if(item.total){
      const progress=document.createElement('small')
      progress.textContent=[item.passed+` ${t("из")} `+item.total,item.current].filter(Boolean).join(' · ')
      node.append(progress)
    }
    node.append(state)
    node.ondragstart=e=>{
      drag=item
      if(e.dataTransfer){
        e.dataTransfer.effectAllowed='move'
        e.dataTransfer.setData('text/plain',String(item.id))
      }
      node.classList.add('moving')
    }
    node.ondragend=()=>{
      drag=null
      node.classList.remove('moving')
      grid.querySelectorAll('.target').forEach(col=>col.classList.remove('target'))
    }
    return node
  }

  function column(lane:Lane,items:Summary[],total:number){
    const col=document.createElement('div')
    col.className='lane'
    const title=document.createElement('h3')
    title.textContent=lane.name+' · '+total
    title.title=`${t("При переносе —")} `+statuses[lane.states[0]]
    col.append(title)
    const offset=offsets.get(lane.name)??0
    for(const item of items.slice(0,pageSize))col.append(card(item))
    if(!items.length){
      const empty=document.createElement('small')
      empty.textContent=t("Нет вакансий")
      col.append(empty)
    }
    if(total>pageSize){
      const tools=document.createElement('div')
      tools.className='lane-pages'
      for(const [label,next,disabled] of [[t('Назад'),offset-pageSize,offset<=0],[t('Далее'),offset+pageSize,offset+pageSize>=total]] as const){
        const step=document.createElement('button')
        step.textContent=label;step.disabled=disabled;step.ariaLabel=lane.name+' · '+label
        step.onclick=()=>{offsets.set(lane.name,next);void refresh()}
        tools.append(step)
      }
      col.append(tools)
    }
    col.ondragover=e=>{
      if(!drag||lane.states.includes(drag.status))return
      e.preventDefault()
      if(e.dataTransfer)e.dataTransfer.dropEffect='move'
      col.classList.add('target')
    }
    col.ondragleave=e=>{
      if(!col.contains(e.relatedTarget as Node|null))col.classList.remove('target')
    }
    col.ondrop=e=>{
      e.preventDefault()
      col.classList.remove('target')
      if(drag&&!lane.states.includes(drag.status))void move(drag,lane.states[0])
      drag=null
    }
    return col
  }

  let previousScope=''
  async function refresh(){
    const key=scopeKey(effectiveScope('board'));if(key!==previousScope){previousScope=key;offsets.clear();grid.replaceChildren();drag=null}
    const seq=++generation
    try{
      const values=custom()
      const lanes=values.length?[...standardLanes,{name:language==='en'?'Custom statuses':'Свои статусы',states:values}]:standardLanes
      const data=await invoke<Record<string,Page>>('board',{scope:effectiveScope('board'),limits:lanes.map(lane=>({
        states:lane.states,limit:pageSize,offset:offsets.get(lane.name)??0
      }))})
      if(seq!==generation)return
      let retry=false
      for(const lane of lanes){
        const total=data[lane.states[0]].total,offset=offsets.get(lane.name)??0
        if(offset&&offset>=total){offsets.set(lane.name,Math.max(0,Math.floor((total-1)/pageSize)*pageSize));retry=true}
      }
      if(retry){void refresh();return}
      const left=grid.scrollLeft
      const positions=Array.from(grid.children,c=>c.scrollTop)
      grid.replaceChildren(...lanes.map(lane=>{
        const page=data[lane.states[0]]
        return column(lane,page.items,page.total)
      }))
      grid.scrollLeft=left
      Array.from(grid.children).forEach((c,i)=>c.scrollTop=positions[i]??0)
    }catch{
      if(seq===generation)notice.textContent=t("Не удалось загрузить доску. Откройте её повторно.")
    }
  }
  return {root,refresh}
}
