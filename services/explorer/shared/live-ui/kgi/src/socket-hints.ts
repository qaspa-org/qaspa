import { io } from "socket.io-client";
import type { SubscribeDagHints } from "../../application/use-dag";

/** Landing owns one connection while visible; Explorer injects its existing connection. */
export function createSocketHints(origin?:string):SubscribeDagHints {
  return wake=>{
    const socket=io(origin || window.location.origin,{
      path:"/ws/socket.io",autoConnect:false,transports:["websocket"],
      reconnection:true,reconnectionDelay:500,reconnectionDelayMax:5000,
    });
    const connected=()=>{socket.emit("join-room","blocks");wake();};
    const added=(event:unknown)=>wake(event);
    const reset=()=>wake();
    socket.on("connect",connected);socket.on("disconnect",reset);socket.on("dag-reset",reset);socket.on("new-block",added);socket.connect();
    return()=>{socket.off("connect",connected);socket.off("disconnect",reset);socket.off("dag-reset",reset);socket.off("new-block",added);socket.disconnect();};
  };
}
