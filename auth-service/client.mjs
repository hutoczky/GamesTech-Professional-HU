// Candidate client for the independent HU auth service. Never load from production until verified deployment.
const enc = new TextEncoder();
const hex = b => Array.from(new Uint8Array(b),n=>n.toString(16).padStart(2,'0')).join('');
const random = n => hex(crypto.getRandomValues(new Uint8Array(n)));
export const createAccountId=()=>random(16);
export const createRecoveryCode=()=>random(32);
export function formatRecoveryCode(s){return s.toUpperCase().match(/.{1,8}/g).join('-');}
export function normalizeRecoveryCode(s){return s.replace(/[-\s]/g,'').toLowerCase();}
export async function deriveCredential(id,password){
 if(!/^[a-f0-9]{32}$/.test(id)||typeof password!=='string'||password.length<12||password.length>1024)throw Error('Legalább 12 karakteres jelszó szükséges.');
 const salt=enc.encode('GamesTech-HU-central-auth/v1/'+id);
 const k=await crypto.subtle.importKey('raw',enc.encode(password),'PBKDF2',false,['deriveBits']);
 return hex(await crypto.subtle.deriveBits({name:'PBKDF2',hash:'SHA-256',salt,iterations:600000},k,256));
}
export function apiClient(base,transport=fetch){
 const url=new URL(base);if(url.protocol!=='https:'||url.username||url.password||url.search||url.hash||url.pathname!=='/')throw Error('invalid origin');
 return async(op,data,sessionToken)=>{
  const response=await transport(url.origin+'/v1/'+op,{method:'POST',credentials:'omit',cache:'no-store',redirect:'error',headers:{'Content-Type':'application/json',...(sessionToken?{[url.origin==='https://gamestech-hu-auth.solidguppy512.chatgpt.site'?'X-GamesTech-Session':'Authorization']:'Bearer '+sessionToken}:{})},body:JSON.stringify(data)});
  return {status:response.status,...await response.json()};
 };
}
