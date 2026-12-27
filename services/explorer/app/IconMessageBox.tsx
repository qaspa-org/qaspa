import Button from "./Button";
import ErrorIcon from "./assets/404.svg";
import Data from "./assets/data.svg";
import { useNavigate } from "react-router";

interface DataMessageProps {
  goBack?: boolean;
  icon: "data" | "error";
  title: string;
  description: string | React.ReactNode;
}

export default function IconMessageBox(props: DataMessageProps) {
  const navigate = useNavigate();
  const iconClassName = "h-24 w-24";

  return (
    <div className="flex w-full flex-col items-center rounded-4xl bg-white dark:bg-slate-800 px-4 py-12 sm:py-24">
      {props.icon == "data" && <Data className={iconClassName} />}
      {props.icon == "error" && <ErrorIcon className={iconClassName} />}

      <div className="mt-4 mb-6">
        <div className="flex flex-col items-center justify-center">
          <div className="text-xl font-medium dark:text-gray-100">{props.title}</div>
          <div className="text-center dark:text-gray-300">{props.description}</div>
        </div>
      </div>
      {props.goBack && <Button className="h-10" value="Go back" primary onClick={() => navigate(-1)} />}
    </div>
  );
}
