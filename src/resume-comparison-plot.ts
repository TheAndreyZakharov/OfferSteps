import { chartTooltip } from './chart-tooltip'
import { el, number, percent, tr } from './insight-model'
import { scopeLabel } from './resume-scope'
import type { Axis, Datum, Series } from './resume-comparison-model'

const ns='http://www.w3.org/2000/svg'
const dash=['','7 4','2 4']
export const symbols=['●','◆','■']
const paint=(slot:number)=>'var(--resume-series-'+slot+')'
function svg(tag:string,attrs:Record<string,string|number>={}){
  const node=document.createElementNS(ns,tag)
  for(const [key,value] of Object.entries(attrs))node.setAttribute(key,String(value))
  return node
}
function caption(parent:SVGElement,x:number,y:number,value:string,align='middle'){
  const node=svg('text',{x,y,'text-anchor':align});node.textContent=value;parent.append(node)
}
export const valueLabel=(d:Datum)=>number(d.count)+' / '+number(d.total)+' · '+percent(d.count,d.total)
const value=(d:Datum,rate:boolean)=>rate?d.total?100*d.count/d.total:null:d.count
function countTicks(max:number){
  const mag=10**Math.floor(Math.log10(Math.max(1,max/4)))
  const step=([1,2,5,10].find(x=>x*mag>=max/4)??10)*mag
  return Array.from({length:Math.max(1,Math.ceil(max/step))+1},(_,i)=>i*step)
}
type Open=(s:Series,d:Datum,label:string)=>void
export function comparePlot(axes:Axis[],all:Series[],shown:Set<number>,rate:boolean,open:Open){
  const view=el('div');view.className='resume-plot-scroll';view.tabIndex=0
  const title=rate?tr('Доля откликов, %','Share of submissions, %'):tr('Количество вакансий','Number of applications')
  view.ariaLabel=title
  if(!axes.length||!all.some(s=>shown.has(s.slot))){view.textContent=tr('Нет видимых рядов.','No visible series.');return view}
  const width=Math.max(470,Math.min(1100,axes.length*42)),lg=48,rg=48,base=141,top=17
  const plot=svg('svg',{viewBox:'0 0 '+width+' 172',role:'group','aria-label':title})
  plot.style.minWidth=width+'px'
  const ticks=rate?[0,25,50,75,100]:countTicks(Math.max(0,...axes.flatMap(a=>a.values.filter((_,i)=>shown.has(all[i].slot)).map(d=>d.count))))
  const y=(v:number)=>base-(base-top)*v/ticks[ticks.length-1]
  const x=(i:number)=>axes.length===1?width/2:lg+(width-lg-rg)*i/(axes.length-1)
  for(const t of ticks){
    const line=svg('line',{x1:lg-10,x2:width-rg+10,y1:y(t),y2:y(t),stroke:'var(--line)'})
    plot.append(line);caption(plot,lg-14,y(t)+4,number(t)+(rate?'%':''),'end')
  }
  axes.forEach((a,i)=>{if(axes.length<=6||i===0||i===axes.length-1||i===Math.floor(axes.length/2))caption(plot,x(i),161,a.short)})
  // Slight, fixed within-bucket offsets keep coincident marks separately targetable.
  for(const [j,s] of all.entries()){
    if(!shown.has(s.slot))continue
    const color=paint(s.slot),dx=[0,-7,7][s.slot]
    let drawing=false,path=''
    axes.forEach((a,i)=>{
      const v=value(a.values[j],rate)
      if(v===null){drawing=false;return} // no rate with no submissions: leave a gap rather than joining through it.
      path+=(drawing?' L ':' M ')+(x(i)+dx)+' '+y(v);drawing=true
    })
    plot.append(svg('path',{d:path,fill:'none',stroke:color,'stroke-width':2,'stroke-dasharray':dash[s.slot],'pointer-events':'none'}))
  }
  for(const [j,s] of all.entries()){
    if(!shown.has(s.slot))continue
    const color=paint(s.slot)
    axes.forEach((a,i)=>{
      const d=a.values[j],v=value(d,rate);if(v===null)return
      const cx=x(i)+[0,-7,7][s.slot],cy=y(v),g=svg('g',{transform:'translate('+cx+','+cy+')',tabindex:0})
      const label=scopeLabel(s.scope)+' · '+a.label+' · '+valueLabel(d)
      const mark=s.slot===0?svg('circle',{r:3.5}):s.slot===1?svg('path',{d:'M 0 -4.5 L 4.5 0 L 0 4.5 L -4.5 0 Z'}):svg('rect',{x:-3.5,y:-3.5,width:7,height:7})
      mark.setAttribute('fill',color);g.append(svg('circle',{r:5.8,fill:'transparent'}),mark)
      g.setAttribute('aria-label',label);g.setAttribute('role',d.count?'button':'img');chartTooltip(g,label)
      if(d.count){g.addEventListener('click',()=>open(s,d,a.label));g.addEventListener('keydown',e=>{if(e.key==='Enter'||e.key===' '){e.preventDefault();open(s,d,a.label)}})}
      plot.append(g)
    })
  }
  view.append(plot);return view
}

export function compareTable(axes:Axis[],series:Series[],open:Open,monthly:boolean){
  const box=el('div');box.className='resume-compare-table';box.tabIndex=0
  const table=el('table'),thead=table.createTHead().insertRow();table.createCaption().textContent=tr('Количество / отклики · доля','Count / submissions · share')
  for(const label of [monthly?tr('Месяц отклика','Submission month'):tr('Этап / исход','Milestone / outcome'),...series.map(s=>symbols[s.slot]+' '+scopeLabel(s.scope))]){
    const th=el('th',label);th.scope='col';thead.append(th)
  }
  const body=table.createTBody()
  for(const a of axes){
    const row=body.insertRow(),heading=el('th',a.label);heading.scope='row';row.append(heading)
    a.values.forEach((d,i)=>{
      const td=row.insertCell(),b=el('button',valueLabel(d));b.type='button'
      b.ariaLabel=scopeLabel(series[i].scope)+' · '+a.label+' · '+valueLabel(d);b.disabled=!d.count
      b.onclick=()=>open(series[i],d,a.label);td.append(b)
    })
  }
  box.append(table);return box
}
