import { t, language } from './locale'
import {noteEditor} from './markdown'
import { invoke } from '@tauri-apps/api/core'

type Stage = Record<string,string|number|null> & {key:string,name:string,state:string,scheduled:string}
type Version = {version:number,time:number,items:Stage[]}
const states = {pending:t("В планах"),scheduled:t("Назначен"),passed:t("Пройден"),failed:t("Не пройден"),skipped:t("Пропущен")}
const fields = [
  ['scheduled',t("Дата и время"),'datetime-local'], ['minutes',t("Длительность, мин"),'number'],
  ['kind',language==='en'?'Stage type':'Тип этапа','select'],
  ['feedback_at',language==='en'?'Feedback received at':'Когда получен ответ','datetime-local'],
  ['interview_rating',language==='en'?'Interview · 1–5':'Собеседование · 1–5','number'],
  ['participants',t("Участники")], ['questions',t("Вопросы")], ['answers',t("Мои ответы")],
  ['feedback',t("Обратная связь")], ['rating',t("Выступление · 1–5"),'number'],
  ['preparation',t("Подготовка · 1–5"),'number'], ['notes',t("Заметки")], ['result',t("Результат")],
  ['reason',t("Причина отказа")], ['recommendations',t("Что подготовить")]
]
function action(text:string,run:()=>void) {
  const btn=document.createElement('button')
  btn.type='button'
  btn.textContent=text
  btn.onclick=run
  return btn
}

export function stageEditor(root:HTMLDetailsElement){
  let version=0, items:Stage[]=[], generation=0, ready=false
  const caption=document.createElement('p')
  const list=document.createElement('div')
  const tools=document.createElement('div')
  const history=document.createElement('div')
  root.append(caption,list,tools,history)
  const changed=()=>root.dispatchEvent(new Event('offersteps-stage-change',{bubbles:true}))
  function summarize(){
    const done=items.filter(s=>s.state==='passed').length
    const active=items.filter(s=>['pending','scheduled'].includes(s.state))
    const next=active.map(s=>s.scheduled).filter(Boolean).sort()[0]
    caption.textContent=items.length ? [
      `${t("Пройдено")} `+done+` ${t("из")} `+items.length,
      active[0]?.name,
      next ? new Date(next).toLocaleString(language,{dateStyle:'short',timeStyle:'short'}) : ''
    ].filter(Boolean).join(' · ') : t("Добавьте этапы в порядке прохождения")
  }
  function render(open?:Stage){
    summarize()
    list.replaceChildren()
    items.forEach((s,i)=>{
      const section=document.createElement('details')
      const summary=document.createElement('summary')
      const title=()=>summary.textContent=(i+1)+'. '+(s.name||t("Новый этап"))+' · '+states[s.state as keyof typeof states]
      title()
      section.open=s===open
      section.append(summary)
      const grid=document.createElement('div')
      grid.className='stage-grid'
      for(const [key,label,type] of [['name',t("Этап"),'text'],['state',t("Статус"),'select'],...fields]){
        const field=document.createElement('label')
        field.textContent=label
        const input=type==='select'?document.createElement('select'):type?document.createElement('input'):document.createElement('textarea')
        if(input instanceof HTMLSelectElement){
          const options=key==='kind'?{'':t('Не указано'),interview:language==='en'?'Interview':'Собеседование',other:language==='en'?'Other':'Другое'}:states
          for(const [k,v] of Object.entries(options))input.add(new Option(v,k))
        }else if(input instanceof HTMLInputElement){
          input.type=type
          if(key==='name'){input.required=true;input.pattern='.*\\S.*'}
          if(type==='number'){input.min='1';input.max=key==='minutes'?'10080':'5'}
        }
        input.name=key
        input.value=String(s[key]??'')
        input.oninput=()=>{
          s[key]=type==='number'?(input.value?Number(input.value):null):input.value
          title()
          summarize()
        }
        input.oninvalid=()=>{section.open=true;root.open=true}
        field.append(input)
        grid.append(field)
        if(key==='notes'&&input instanceof HTMLTextAreaElement)noteEditor(input)
      }
      const move=(to:number)=>{
        items.splice(i,1)
        items.splice(to,0,s)
        changed()
        render(s)
      }
      const up=action(t("↑ Выше"),()=>move(i-1))
      const down=action(t("↓ Ниже"),()=>move(i+1))
      up.disabled=i===0
      down.disabled=i===items.length-1
      section.append(grid,up,down,action(t("Убрать этап"),()=>{
        items.splice(i,1)
        changed()
        render()
        const undo=action(t("Вернуть «")+(s.name||t("Новый этап"))+'»',()=>{
          items.splice(i,0,s)
          changed()
          undo.remove()
          render(s)
        })
        list.after(undo)
      }))
      list.append(section)
    })
  }
  function add(name:string){
    const stage={key:crypto.randomUUID(),name,kind:name?'interview':'',state:'pending',scheduled:''}
    items.push(stage)
    changed()
    render(stage)
    list.querySelector<HTMLInputElement>('details[open] input')?.focus()
  }
  async function previous(id:number,before:number,seq:number){
    const older=await invoke<Version|null>('stages',{id,before})
    if(seq!==generation)return
    if(!older){history.append(t("Начало истории"));return}
    const box=document.createElement('details')
    const title=document.createElement('summary')
    title.textContent=new Date(older.time*1000).toLocaleString(language)+' · '+older.items.length+` ${t("этапов")}`
    box.append(title)
    for(const stage of older.items){
      const p=document.createElement('p')
      p.textContent=[stage.name,states[stage.state as keyof typeof states],...fields.filter(([k])=>stage[k]).map(([k,l])=>l+' — '+stage[k])].join('\n')
      box.append(p)
    }
    history.append(box)
    more(id,older.version,seq)
  }
  function more(id:number,before:number,seq:number){
    const btn=action(t("Предыдущая версия"),()=>{
      btn.remove()
      previous(id,before,seq).catch(()=>{if(seq===generation)history.append(t("Не удалось загрузить историю"))})
    })
    history.append(btn)
  }
  return {
    async reset(id:number|null){
      const seq=++generation
      ready=false
      root.open=false
      root.replaceChildren(root.querySelector("summary")!,caption,list,tools,history)
      list.replaceChildren()
      tools.replaceChildren()
      history.replaceChildren()
      caption.textContent=t("Загрузка…")
      try{
        const data=id ? await invoke<Version|null>('stages',{id,before:null}):null
        if(seq!==generation)return
        version=data?.version??0
        items=data?.items??[]
        ready=true
        render()
        tools.append(action(t("＋ Этап"),()=>add('')),action(t("＋ HR-скрининг"),()=>add(t("HR-скрининг"))),action(t("＋ Техинтервью"),()=>add(t("Техническое интервью"))))
        if(id&&version)more(id,version,seq)
      }catch{if(seq===generation)caption.textContent=t("Этапы недоступны. Откройте карточку заново.")}
    },
    recover(snapshot:{items:Stage[],version:number}){
      if(!ready||snapshot.version!==version||!Array.isArray(snapshot.items)||snapshot.items.length>256)return false
      if(!snapshot.items.every(s=>s&&typeof s.name==='string'&&typeof s.key==='string'&&Object.hasOwn(states,s.state)))return false
      items=snapshot.items
      render()
      return true
    },
    read:()=>ready?{items,version}:null
  }
}
