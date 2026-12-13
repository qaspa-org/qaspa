import { HomePage } from "../src/features/marketing/interface/components/home-page";
import { SiteHeader } from "../src/features/site-chrome/interface/components/site-header";
import { SiteFooter } from "../src/features/site-chrome/interface/components/site-footer";

export default function Page(): React.ReactElement {
  return <><SiteHeader/><HomePage/><SiteFooter/></>;
}
