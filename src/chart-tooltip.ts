import './chart-tooltip.css'

let tip:HTMLDivElement|null=null,anchor:Element|null=null,observer:MutationObserver|null=null
let cursor:{x:number;y:number}|null=null
function hide(node?:Element) {
  if(node&&anchor!==node)return
  tip?.remove();tip=null;anchor=null;cursor=null;observer?.disconnect();observer=null
}
function position(x:number,y:number){
  if(!tip)return
  const gap=14,w=tip.offsetWidth,h=tip.offsetHeight
  tip.style.left=Math.max(8,Math.min(x+gap,window.innerWidth-w-8))+'px'
  tip.style.top=Math.max(8,y+h+gap>window.innerHeight?y-h-gap:y+gap)+'px'
}
function show(node:Element,content:string,x:number,y:number) {
  if(anchor!==node){
    hide();anchor=node;tip=document.createElement('div');tip.className='chart-tooltip';tip.setAttribute('aria-hidden','true')
    document.body.append(tip);observer=new MutationObserver(()=>{if(anchor&&!anchor.isConnected)hide()})
    observer.observe(document.body,{childList:true,subtree:true})
  }
  tip!.textContent=content;position(x,y)
}
/** Pointer and keyboard focus share the same local, viewport-clamped tooltip.
 * Accessible names on marks remain available independently of the tooltip. */
export function chartTooltip(node:Element,content:string) {
  const pointer=(e:Event)=>{
    const p=e as PointerEvent;if(p.pointerType==='touch')return
    if(anchor!==node)show(node,content,p.clientX,p.clientY)
    else position(p.clientX,p.clientY)
    cursor={x:p.clientX,y:p.clientY}
  }
  node.addEventListener('pointerenter',pointer)
  node.addEventListener('pointermove',pointer)
  node.addEventListener('pointerleave',()=>hide(node))
  node.addEventListener('focus',()=>{const r=node.getBoundingClientRect();show(node,content,r.x+r.width/2,r.bottom)})
  node.addEventListener('blur',()=>hide(node))
  node.addEventListener('click',()=>hide(node))
}
document.addEventListener('pointerdown',()=>hide(),true)
document.addEventListener('keydown',e=>{if(e.key==='Escape')hide()})
function updatePosition(){
  if(!anchor||!tip)return
  const rect=anchor.getBoundingClientRect()
  if(rect.bottom<0||rect.right<0||rect.top>innerHeight||rect.left>innerWidth){hide();return}
  if(cursor&&cursor.x>=rect.left&&cursor.x<=rect.right&&cursor.y>=rect.top&&cursor.y<=rect.bottom&&anchor.matches(':hover')){
    position(cursor.x,cursor.y)
  }else if(document.activeElement===anchor){
    cursor=null;position(rect.x+rect.width/2,rect.bottom)
  }else hide()
}
document.addEventListener('scroll',updatePosition,true)
window.addEventListener('resize',updatePosition)
