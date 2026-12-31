import { chartTooltip } from './chart-tooltip'
import { tr, number, percent, statusName, dateName, el, btn } from './insight-model'
import './funnel-visual.css'

export type Bucket='active'|'stale'|'scheduled'|'overdue'|'accepted'|'rejected'|'withdrawn'|'silent'|'closed'|'archived'|'unmapped'
export type Progress={as_of:string;attention_days:number;rows:{phase:number;bucket:Bucket;count:number}[]}
const phases=[
  tr('Отклик и рассмотрение','Submission & review'),
  tr('Приглашение и назначение','Invitation & scheduling'),
  tr('Интервью, задания и переговоры','Interview, assessment & negotiation'),
  tr('Решение по офферу','Offer decision'),
  tr('Принятый оффер','Accepted offer'),
  tr('Этап не классифицирован','Unmapped phase')
]
const labels:Record<Bucket,string>={
  active:tr('В работе','In progress'),stale:tr('Без обновлений','No updates'),scheduled:tr('Есть будущая дата','Upcoming date'),
  overdue:tr('Прошедшая дата без отметки','Past date, not marked done'),accepted:tr('Принят','Accepted'),
  rejected:tr('Отказ работодателя','Employer rejected'),withdrawn:tr('Отказ кандидата / от оффера','Candidate withdrew / declined'),
  silent:tr('Нет ответа','No response'),closed:tr('Вакансия закрыта','Closed'),archived:tr('Архив','Archived'),
  unmapped:tr('Нет однозначного статуса','Unmapped status')
}
const order:Bucket[]=['stale','overdue','active','scheduled','rejected','silent','withdrawn','closed','archived','accepted','unmapped']
export const bucketLabel=(key:Bucket)=>labels[key]
export const phaseLabel=(step:number)=>phases[step]
function explanation(key:Bucket,progress:Progress){
  return ({
    active:tr('Есть недавняя запись об активности, либо её дата неизвестна; будущей даты нет.','Recent or undated recorded activity, without a scheduled date.'),
    stale:tr('Не менее ','At least ')+progress.attention_days+tr(' календарных дней без записанных обновлений; нет предстоящей даты.',' calendar days without recorded updates; no upcoming date.'),
    scheduled:tr('У незавершённого этапа или оффера есть дата сегодня или позже.','An incomplete stage or offer has a date today or later.'),
    overdue:tr('Дата незавершённого этапа или решения по офферу уже прошла. Проверьте, актуальна ли запись.','An incomplete stage or offer decision has a past date. Check whether the record is up to date.'),
    accepted:tr('Текущий статус: оффер принят.','Current status: offer accepted.'),
    rejected:tr('Текущий статус: отказ работодателя.','Current status: employer rejection.'),
    withdrawn:tr('Текущий статус: отказ кандидата либо отклонённый оффер.','Current status: candidate withdrawal or declined offer.'),
    silent:tr('Текущий статус: нет ответа. Это не доказательство отказа работодателя или ATS.','Current status: no response. This does not prove employer or ATS rejection.'),
    closed:tr('Текущий статус: вакансия закрыта.','Current status: closed.'),
    archived:tr('Карточка архивирована, без итогового статуса.','Archived card without a terminal status.'),
    unmapped:tr('Сохранённый или пользовательский статус не задаёт однозначный этап.','Saved or custom status does not identify an unambiguous phase.')
  })[key]
}

export function milestoneVisual(names:string[],counts:number[],overlap:number[],select:(step:number)=>void) {
  const root=el('div');root.className='funnel-visual'
  root.append(el('h3',tr('Достигнутые этапы','Milestones reached')))
  const desc=el('p',tr('Ширина верхней грани показывает число вакансий, достигших этапа. При пропуске этапов воронка может расширяться.',
    'The width at the top of each tier shows applications reaching that milestone. Skipped milestones can make the funnel widen.'))
  root.append(desc)
  const graph=el('div');graph.className='funnel-shape';const controls:HTMLButtonElement[]=[]
  names.forEach((name,i)=>{
    const count=counts[i],share=percent(count,counts[0]),row=btn('',()=>{if(count)select(i)})
    row.className='funnel-tier';row.setAttribute('aria-controls','funnel-historical-members');row.dataset.step=String(i);row.ariaDisabled=String(!count);row.ariaPressed='false'
    const track=el('span');track.className='funnel-tier-track'
    const tier=el('i');tier.style.width=(count/counts[0]*100)+'%'
    const taper=count?(i<names.length-1?Math.min(1,counts[i+1]/count):.8):1
    tier.style.setProperty('--inset',(1-taper)*50+'%')
    tier.dataset.count=String(count)
    track.append(tier)
    const label=el('span');label.className='funnel-tier-label';label.append(el('span',name),el('b',number(count)),el('small',share))
    row.append(track,label)
    const detail=name+' · '+number(count)+' / '+number(counts[0])+' ('+share+')'+(i?'\n'+tr('Конверсия с прошлого этапа: ','Conversion from previous milestone: ')+percent(overlap[i-1],counts[i-1]):'')
    row.ariaLabel=detail.replace('\n','. ');chartTooltip(row,detail)
    graph.append(row);controls.push(row)
  })
  root.append(graph)
  return {root,select:(step:number|null)=>controls.forEach((row,i)=>row.ariaPressed=String(step===i))}
}

export function pipeline(progress:Progress,total:number,click:(phase:number,bucket:Bucket,count:number,title:string,button:HTMLButtonElement)=>void) {
  const root=el('div');root.className='pipeline-map'
  root.append(el('h3',tr('Где находятся отклики сейчас','Where applications are now')),
    el('p',tr('Каждая вакансия с откликом учитывается ровно один раз: по текущему этапу и состоянию. Для завершённых — последний известный этап. Неизвестные и пропущенные этапы не придумываются.',
      'Each submitted application appears exactly once, by current phase and state. Finished applications use the last known phase. Unknown and skipped phases are not inferred.')))
  if(!progress.rows.length){root.append(el('p',tr('Нет записей для этой выборки.','No records in this cohort.')));return root}
  const scale=Math.max(1,Math.ceil(total/200))
  const summary=el('div');summary.className='pipeline-summary'
  const attention=progress.rows.filter(r=>r.bucket==='stale'||r.bucket==='overdue').reduce((n,r)=>n+r.count,0)
  const count=el('b',number(attention))
  summary.append(count,el('span',tr('Требуют проверки · без обновлений ≥ ','Need review · no updates ≥ ')+progress.attention_days+
    tr(' дн. или прошедшая дата',' days or a past date')))
  root.append(summary,el('p',tr('На ','As of ')+dateName(progress.as_of)+' · '+number(total)+tr(' вакансий',' applications')+' · '+
    (scale===1?tr('1 точка = 1 отклик','1 dot = 1 application'):tr('1 полная точка = ','1 full dot = ')+number(scale)+tr(' откликов; неполная точка — остаток',' applications; partial dot = remainder'))))
  const map=el('div');map.className='pipeline-phases'
  phases.forEach((name,phase)=>{
    const rows=progress.rows.filter(r=>r.phase===phase),count=rows.reduce((n,r)=>n+r.count,0)
    if(phase===5&&!count)return
    const card=el('div');card.className='pipeline-phase';card.dataset.phase=String(phase)
    const header=el('div');header.className='pipeline-phase-heading';header.append(el('h4',name),el('b',number(count)));card.append(header)
    if(!count){card.append(el('small',tr('Нет вакансий на этом этапе','No applications in this phase')));map.append(card);return}
    for(const kind of order){
      const row=rows.find(r=>r.bucket===kind);if(!row?.count)continue
      const state=btn('',()=>click(phase,kind,row.count,name+' · '+labels[kind],state));state.className='pipeline-state';state.setAttribute('aria-controls','funnel-progress-members');state.dataset.bucket=kind;state.ariaPressed='false'
      const heading=el('span');heading.className='pipeline-state-heading';heading.append(el('span',labels[kind]),el('b',number(row.count)))
      const dots=el('span');dots.className='pipeline-dots';dots.ariaHidden='true'
      for(let rest=row.count;rest>0;rest-=scale){
        const dot=el('i');dot.style.setProperty('--part',Math.min(rest,scale)/scale*100+'%');dots.append(dot)
      }
      state.append(heading,dots)
      const details=name+' · '+labels[kind]+'\n'+number(row.count)+' / '+number(total)+' ('+percent(row.count,total)+')\n'+explanation(kind,progress)
      state.ariaLabel=details.replaceAll('\n','. ');chartTooltip(state,details);card.append(state)
    }
    map.append(card)
  })
  root.append(map,el('p',tr('Здесь учитываются только записи приложения, а не фактическая скорость ответа работодателя. Будущая дата не считается задержкой. «Нет ответа» и отказы выделены отдельно.',
    'This measures recorded activity, not the employer’s actual response speed. A future date is not a delay. No-response and rejection outcomes are shown separately.')))
  return root
}
export function memberSubtitle(member:{status?:string;last_activity?:string;planned_day?:string;applied:string}){
  return [member.status===undefined?'':statusName(member.status),tr('Отклик: ','Submitted: ')+dateName(member.applied),
    member.last_activity?tr('Последняя запись: ','Last update: ')+dateName(member.last_activity):'',
    member.planned_day?tr('Дата этапа / решения: ','Stage / decision date: ')+dateName(member.planned_day):''].filter(Boolean).join(' · ')
}
