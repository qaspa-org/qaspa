import type { SubscribeDagHints } from "../../application/use-dag";
import type { Socket } from "socket.io-client";

/** Landing owns one connection while visible; Explorer injects its existing connection. */
export function createSocketHints(origin?:string):SubscribeDagHints {
  return wake=>{
    let disposed=false;
    let socket:Socket|undefined;
    // Load the client only when the live section actually becomes visible.
    void import("socket.io-client").then(({io})=>{
      if(disposed)return;
      const active=io(origin || window.location.origin,{
        path:"/ws/socket.io",autoConnect:false,transports:["websocket"],
        reconnection:true,reconnectionDelay:500,reconnectionDelayMax:5000,
      });
      socket=active;
      const connected=()=>{active.emit("join-room","blocks");wake();};
      const added=(event:unknown)=>wake(event);
      const reset=()=>wake();
      active.on("connect",connected);active.on("disconnect",reset);active.on("dag-reset",reset);active.on("new-block",added);active.connect();
    }).catch(()=>{});
    return ()=>{disposed=true;socket?.off();socket?.disconnect();socket=undefined;};
  };
}
