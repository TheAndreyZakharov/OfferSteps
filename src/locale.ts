/** Settings affect interface copy only. Database values, including custom
 * status and stage names, are never used as translation keys. */
export type Language='ru'|'en'
const supported=(value:string|null):value is Language=>value==='ru'||value==='en'
function chooseLanguage():Language{
  try{const saved=localStorage.getItem('offersteps.language');if(supported(saved))return saved}catch{ /* No local storage. */ }
  for(const tag of navigator.languages??[navigator.language]){
    const code=tag.toLowerCase().split('-')[0]
    if(supported(code))return code
  }
  return 'en'
}
export const language=chooseLanguage()
export function setLanguage(value:Language){
  if(value===language)return
  try{localStorage.setItem('offersteps.language',value)}catch{return}
  window.location.reload()
}

import {english} from './messages'
export function t(message:keyof typeof english):string{
  return language==='en'?english[message]:message
}
